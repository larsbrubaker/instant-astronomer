//! # Native Shell for Instant-Astronomer
//!
//! Thinnest possible desktop shim: everything platform-generic (winit
//! window + event loop, wgpu surface, input forwarding, frame painting,
//! device-loss recovery) lives in the published `agg-gui-shell` crate.
//! This file contributes only what is genuinely specific to
//! Instant-Astronomer on desktop: the [`AstronomerPlatform`]
//! implementation, the per-frame clock tick, and the crash reporter (panics
//! are saved in the per-user config folder and offered on the next start).

use std::rc::Rc;
use std::sync::Arc;

use agg_gui_shell::{run, Frame, ShellConfig, ShellError, ShellHost};
use instant_astronomer_core::{
    build_astronomer_app_with, load_default_font, AstronomerHandles, AstronomerPlatform,
};

/// Desktop implementation of the platform capability surface.
struct NativePlatform;

impl AstronomerPlatform for NativePlatform {
    fn request_geolocation(&self, apply: Rc<dyn Fn(f64, f64)>) {
        // Desktop has no geolocation service; report the Royal Observatory
        // Greenwich so the button still demonstrates the full pipeline.
        eprintln!("Geolocation: no OS location service; using Greenwich Royal Observatory");
        apply(51.4769, 0.0);
    }

    fn local_offset_minutes(&self) -> i32 {
        // `now_local()` consults the OS time zone (Win32 `GetTimeZoneInformation`
        // on Windows; `/etc/localtime` + tzdata on Unix) and includes DST.
        // Errors mean the platform refused to report a tz — fall back to UTC
        // rather than guess and silently mislead the user.
        time::OffsetDateTime::now_local()
            .map(|d| d.offset().whole_minutes() as i32)
            .unwrap_or(0)
    }
}

/// The app-side seam of the shared shell: everything Instant-Astronomer
/// does *around* the shell-owned frame loop, which today is only the
/// projection-clock tick.
struct AstronomerHost {
    handles: AstronomerHandles,
}

impl ShellHost for AstronomerHost {
    // Advance the projection clock every painted frame so celestial
    // bodies animate.
    fn on_frame(&mut self, _app: &mut agg_gui::App, _frame: &Frame) {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::SystemTime::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i64;
        self.handles.timestamp_ms.set(now);
    }
}

/// The app's display name: the window title and the crash prompt's.
const APP_NAME: &str = "Instant-Astronomer";

fn main() -> Result<(), ShellError> {
    // Panic reports go in the per-user config folder (the app keeps no other
    // settings). Release builds carry the ingest key (CRASH_REPORTER_KEY, the
    // release workflow's secret); other builds keep reports but never send them.
    let reporter = dirs::config_dir().map(|dir| {
        crash_report::install(crash_report::Config::new(
            env!("CARGO_PKG_VERSION"),
            option_env!("CRASH_REPORTER_KEY"),
            dir.join("instant-astronomer"),
        ))
    });

    run(
        ShellConfig::new(APP_NAME).with_logical_size(1024.0, 768.0),
        move |_init| {
            let font = load_default_font();
            // Reports a previous run left: send them, or ask once (the answer
            // is remembered).
            let mut overlays = Vec::new();
            if let Some(reporter) = &reporter {
                match reporter.next_step() {
                    crash_report::NextStep::Send => reporter.send_pending(),
                    crash_report::NextStep::Ask(count) => overlays.push(
                        crash_report::prompt::sheet(reporter, APP_NAME, count, Arc::clone(&font)),
                    ),
                    crash_report::NextStep::Nothing => {}
                }
            }
            let (app, handles) = build_astronomer_app_with(font, NativePlatform, overlays);
            Ok((app, AstronomerHost { handles }))
        },
    )
}
