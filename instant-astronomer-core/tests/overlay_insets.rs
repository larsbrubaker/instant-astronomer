//! The mobile control rail reserves its strip through agg-gui's overlay
//! insets (`instant-astronomer-core/src/lib.rs`, `build_astronomer_app`).
//!
//! This test lives in its own test binary because it switches agg-gui's
//! input profile, which is one setting for the whole process: under a phone
//! profile agg-gui makes every tappable control at least 44 CSS px tall, so
//! a layout test running on another thread of the same process would
//! measure phone-sized buttons (the search panel's centring test did).

use std::rc::Rc;

use agg_gui::{Modifiers, MouseButton};
use instant_astronomer_core::{build_astronomer_app, load_default_font, AstronomerPlatform};

struct NoopPlatform;
impl AstronomerPlatform for NoopPlatform {
    fn request_geolocation(&self, _apply: Rc<dyn Fn(f64, f64)>) {}
}

/// The mobile left rail must reserve its strip with agg-gui's overlay
/// insets whenever it is visible, so the reticle info card (placed via
/// `agg_gui::card`) never renders half-hidden underneath it — the
/// "Algenib card cut off behind the rail" phone bug.
#[test]
fn visible_mobile_rail_reserves_left_inset_for_overlays() {
    agg_gui::input_profile::set_input_profile(agg_gui::input_profile::InputProfile::MobileAndroid);
    agg_gui::ux_scale::set_ux_scale(1.7);
    let (mut app, _handles) = build_astronomer_app(load_default_font(), NoopPlatform);

    let viewport = agg_gui::geometry::Size::new(390.0 * 1.7, 700.0 * 1.7);
    agg_gui::overlay_insets::begin_frame();
    app.layout(viewport);
    assert_eq!(
        agg_gui::overlay_insets::current().left,
        0.0,
        "rail starts hidden — nothing reserved"
    );

    // Tap empty sky to show the control rail, then re-lay out.
    app.on_mouse_down(40.0, 900.0, MouseButton::Left, Modifiers::default());
    app.on_mouse_up(40.0, 900.0, MouseButton::Left, Modifiers::default());
    agg_gui::overlay_insets::begin_frame();
    app.layout(viewport);

    let left = agg_gui::overlay_insets::current().left;
    assert!(
        (40.0..80.0).contains(&left),
        "visible rail must reserve its strip (got left={left})"
    );

    agg_gui::ux_scale::set_ux_scale(1.0);
    agg_gui::input_profile::set_input_profile(agg_gui::input_profile::InputProfile::Desktop);
}
