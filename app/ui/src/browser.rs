// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

//! `WebView2` behaves like a browser unless told otherwise: a context menu with
//! «Reload», F5, printing, and a caret browsing prompt on F7.

use leptos::ev;
use leptos::prelude::*;

/// Marks the page while its window is in the background; motion.css rests then.
pub fn watch_focus() {
    let mark = |away: bool| {
        if let Some(root) = document().document_element() {
            // Only an invalid class name could fail.
            let _ = root.class_list().toggle_with_force("away", away);
        }
    };
    window_event_listener(ev::blur, move |_| mark(true));
    window_event_listener(ev::focus, move |_| mark(false));
}

pub fn disable_page_shortcuts() {
    // Both listeners live as long as the page, so the handles are not kept.
    window_event_listener(ev::contextmenu, |event| {
        // Text fields keep their menu with copy and paste.
        let in_field = event_target::<web_sys::Element>(&event)
            .closest("input, textarea")
            .ok()
            .flatten()
            .is_some();
        if !in_field {
            event.prevent_default();
        }
    });
    window_event_listener(ev::keydown, |event| {
        let code = event.code();
        let function_key = matches!(code.as_str(), "F3" | "F5" | "F7");
        let shortcut = event.ctrl_key()
            && matches!(
                code.as_str(),
                "KeyF" | "KeyG" | "KeyJ" | "KeyP" | "KeyR" | "KeyS" | "KeyU"
            );
        if function_key || shortcut {
            event.prevent_default();
        }
    });
}
