//! # WebAssembly Shell for Instant-Astronomer
//!
//! Thinnest possible browser shim: everything platform-generic (canvas
//! sizing, wgpu/WebGL2 surface, the rAF loop, DOM pointer / wheel /
//! keyboard / clipboard listeners, DPR + client-platform detection) lives
//! in `agg-gui-web-shell`. This crate contributes only what is
//! genuinely specific to Instant-Astronomer in a browser:
//!
//! - the [`AstronomerPlatform`] implementation (navigator.geolocation,
//!   timezone offset, fullscreen toggle),
//! - `#[wasm_bindgen]` exports for the sensor/geolocation results the JS
//!   bootstrap forwards (device orientation needs a JS-side iOS
//!   permission gate; geolocation is auto-requested at page load),
//! - the per-frame projection-clock tick.

#![cfg(target_arch = "wasm32")]

use std::cell::RefCell;
use std::rc::Rc;

use agg_gui::App;
use agg_gui_web_shell::{Backend, RedrawPolicy, WebShellConfig, WebShellHost};
use instant_astronomer_core::{
    build_astronomer_app, load_default_font, AstronomerHandles, AstronomerPlatform,
};
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;

thread_local! {
    /// Live state cells shared with the core app — written by the sensor
    /// and geolocation exports below.
    static HANDLES: RefCell<Option<AstronomerHandles>> = const { RefCell::new(None) };
}

/// Browser implementation of the platform capability surface.
struct WasmPlatform;

impl AstronomerPlatform for WasmPlatform {
    fn local_offset_minutes(&self) -> i32 {
        // `Date.getTimezoneOffset()` returns minutes WEST of UTC with
        // DST applied (e.g. PDT → +420 in JS). The trait wants east-
        // positive minutes (e.g. PDT → -420), so negate.
        -(js_sys::Date::new_0().get_timezone_offset() as i32)
    }

    fn toggle_fullscreen(&self) {
        // Delegate to the document — the browser knows what element
        // wraps the canvas and fires its own `fullscreenchange`.
        let _ = js_sys::eval(
            "if (document.fullscreenElement) { document.exitFullscreen(); } \
             else { document.documentElement.requestFullscreen(); }",
        );
    }

    fn request_geolocation(&self, apply: Rc<dyn Fn(f64, f64)>) {
        let Some(window) = web_sys::window() else {
            return;
        };
        let Ok(geolocation) = window.navigator().geolocation() else {
            web_sys::console::error_1(&JsValue::from_str(
                "navigator.geolocation unavailable (insecure context?)",
            ));
            return;
        };

        let success: Closure<dyn FnMut(web_sys::Position)> =
            Closure::new(move |pos: web_sys::Position| {
                let coords = pos.coords();
                apply(coords.latitude(), coords.longitude());
                agg_gui_web_shell::mark_dirty();
            });
        let error: Closure<dyn FnMut(web_sys::PositionError)> =
            Closure::new(move |err: web_sys::PositionError| {
                web_sys::console::error_1(&JsValue::from_str(&format!(
                    "geolocation error code={} message={}",
                    err.code(),
                    err.message()
                )));
            });

        let _ = geolocation.get_current_position_with_error_callback(
            success.as_ref().unchecked_ref(),
            Some(error.as_ref().unchecked_ref()),
        );

        // Leak so the browser can invoke whichever callback fires.
        success.forget();
        error.forget();
    }
}

/// Advances the projection clock every tick. Celestial-body positions depend
/// on wall time, so the shell runs with [`RedrawPolicy::Continuous`] and the
/// sky repaints every frame.
struct ProjectionClock;

impl WebShellHost for ProjectionClock {
    fn on_tick(&mut self, _app: &mut App) {
        HANDLES.with(|h| {
            if let Some(h) = h.borrow().as_ref() {
                h.timestamp_ms.set(js_sys::Date::now() as i64);
            }
        });
    }
}

#[wasm_bindgen(start)]
pub fn start() {
    let config = WebShellConfig::new("astronomer-canvas")
        .with_backend(Backend::WebGl2)
        .with_device_label("instant-astronomer-wasm")
        .with_redraw_policy(RedrawPolicy::Continuous);
    // A failure is already on the console and in the shell's error panel by
    // the time `start` returns it; there is nothing to add.
    let _ = agg_gui_web_shell::start(config, |_init| {
        let (app, handles) = build_astronomer_app(load_default_font(), WasmPlatform);
        HANDLES.with(|h| *h.borrow_mut() = Some(handles));
        Ok((app, ProjectionClock))
    });
}

/// Push a compass + tilt reading from the browser's `deviceorientation`
/// (or `deviceorientationabsolute`) event into the core's `view_quat`
/// state cell.
///
/// All three W3C Euler angles are forwarded unchanged (just converted to
/// radians) — the core consumes them as a continuous rotation matrix, so
/// it stays well-behaved across the `β = π/2` pole. The JS bootstrap owns
/// the event subscription because iOS requires a user-gesture permission
/// prompt (a DOM concern) before events flow:
///
/// - `alpha_deg`: W3C alpha — CCW from magnetic north. JS hands in
///   `event.alpha` on Android-absolute or `360 - webkitCompassHeading`
///   on iOS so the value is always W3C-CCW.
/// - `beta_deg`: front-to-back tilt. 0 = flat face-up; 90 = upright.
/// - `gamma_deg`: left-to-right tilt (the roll signal).
#[wasm_bindgen]
pub fn on_device_orientation(alpha_deg: f64, beta_deg: f64, gamma_deg: f64) {
    HANDLES.with(|h_cell| {
        if let Some(h) = h_cell.borrow().as_ref() {
            instant_astronomer_core::apply_device_orientation(
                h,
                alpha_deg.to_radians(),
                beta_deg.to_radians(),
                gamma_deg.to_radians(),
            );
        }
    });
    agg_gui_web_shell::mark_dirty();
}

/// Set the user's latitude / longitude in **degrees** directly from the
/// JS bootstrap (the page-load `navigator.geolocation` auto-request).
#[wasm_bindgen]
pub fn set_location_degrees(latitude_deg: f64, longitude_deg: f64) {
    HANDLES.with(|h_cell| {
        if let Some(h) = h_cell.borrow().as_ref() {
            h.latitude.set(latitude_deg);
            h.longitude.set(longitude_deg);
        }
    });
    agg_gui::animation::request_draw();
    agg_gui_web_shell::mark_dirty();
}
