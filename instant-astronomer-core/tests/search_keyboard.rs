//! The on-screen keyboard in the object search. In its own test binary because
//! it reads settings agg-gui keeps for the whole process or thread.

use std::rc::Rc;

use agg_gui::widget::Widget;
use agg_gui::widgets::on_screen_keyboard::EnterAction;
use instant_astronomer_core::{build_astronomer_app, load_default_font, AstronomerPlatform};

struct NoopPlatform;
impl AstronomerPlatform for NoopPlatform {
    fn request_geolocation(&self, _apply: Rc<dyn Fn(f64, f64)>) {}
}

fn any_widget(widget: &dyn Widget, test: &dyn Fn(&dyn Widget) -> bool) -> bool {
    test(widget) || widget.children().iter().any(|c| any_widget(c.as_ref(), test))
}

/// The keyboard draws its key labels in agg-gui's system font; without one
/// every letter key on the phone was blank.
#[test]
fn building_the_app_gives_the_keyboard_a_font() {
    agg_gui::font_settings::set_system_font(None);
    let _app = build_astronomer_app(load_default_font(), NoopPlatform);
    assert!(agg_gui::font_settings::current_system_font().is_some());
}

/// Autocorrect rewrites star names as English words ("Altair" → "altar").
#[test]
fn the_object_search_field_searches_and_is_not_autocorrected() {
    let (app, _handles) = build_astronomer_app(load_default_font(), NoopPlatform);
    assert!(any_widget(app.root(), &|w| {
        let hints = w.text_input_hints();
        w.accepts_text_input() && hints.enter_action == EnterAction::Search && !hints.autocorrect
    }));
}
