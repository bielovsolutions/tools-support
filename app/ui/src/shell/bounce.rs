// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

//! Scrolling past the end of a page stretches it a little, then it springs back,
//! as on a phone. The sidebar stays put. The look is in motion.css.

use leptos::ev;
use leptos::leptos_dom::helpers::TimeoutHandle;
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;
use leptos::web_sys::{Element, HtmlElement};
use std::time::Duration;

/// Only whole pages stretch.
const PAGE: &str = ".main > .page > .content";
/// Lists, menus and dialogs stop at their ends: they have something fixed right
/// above them, and would slide over it.
const FIRM: &str = ".scrim, .menu, .article, .topic-list";
/// The furthest a page stretches, and the share of the wheel it follows.
const REACH: f64 = 72.0;
const GIVE: f64 = 0.3;
/// Quiet after the last step of the wheel before the page lets go.
const HOLD: Duration = Duration::from_millis(110);
const SPRING: Duration = Duration::from_millis(700);

pub(super) fn install() {
    let pull = StoredValue::new(0.0_f64);
    let timer = StoredValue::new(None::<TimeoutHandle>);
    let stretched = StoredValue::new_local(None::<HtmlElement>);
    let listener = window_event_listener(ev::wheel, move |event| {
        if event.ctrl_key() {
            return;
        }
        let Some(area) = event
            .target()
            .and_then(|t| t.dyn_into::<Element>().ok())
            .filter(|t| matches!(t.closest(FIRM), Ok(None)))
            .and_then(|t| t.closest(PAGE).ok().flatten())
            .and_then(|t| t.dyn_into::<HtmlElement>().ok())
        else {
            return;
        };
        let delta = event.delta_y();
        let top = area.scroll_top() <= 0;
        let bottom = area.scroll_top() + area.client_height() >= area.scroll_height() - 1;
        if !(delta < 0.0 && top || delta > 0.0 && bottom) {
            return;
        }
        // The further it is, the harder it gives.
        let now = pull.get_value();
        let next = (now - delta * GIVE * (1.0 - now.abs() / REACH)).clamp(-REACH, REACH);
        pull.set_value(next);
        stretched.set_value(Some(area.clone()));
        let classes = area.class_list();
        let _ = classes.remove_1("back");
        let _ = classes.add_1("bounce");
        let _ = area.style().set_property("--pull", &format!("{next:.1}px"));
        if let Some(timer) = timer.get_value() {
            timer.clear();
        }
        let release = move || {
            let Some(area) = stretched.try_get_value().flatten() else {
                return;
            };
            pull.set_value(0.0);
            let _ = area.class_list().add_1("back");
            let _ = area.style().set_property("--pull", "0px");
            // Once it has landed nothing is left on the element.
            let done = move || {
                let _ = area.class_list().remove_2("bounce", "back");
            };
            timer.set_value(set_timeout_with_handle(done, SPRING).ok());
        };
        timer.set_value(set_timeout_with_handle(release, HOLD).ok());
    });
    on_cleanup(move || listener.remove());
}
