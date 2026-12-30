// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

//! One page serves every window; the window label decides what it shows.

mod browser;
mod components;
mod context;
mod format;
mod hud;
mod icons;
mod ipc;
mod motion;
mod pages;
mod shell;

use leptos::mount::mount_to_body;
use leptos::prelude::*;

fn main() {
    console_error_panic_hook::set_once();
    browser::disable_page_shortcuts();
    browser::watch_focus();
    let label = ipc::window_label();
    mount_to_body(move || {
        let app = context::App::provide();
        match label.as_str() {
            "main" => view! { <shell::MainWindow /> }.into_any(),
            "counter" => view! { <hud::Counter /> }.into_any(),
            "menu" => view! { <hud::Menu /> }.into_any(),
            other => {
                if let Some(id) = other.strip_prefix("overlay-").and_then(|id| id.parse().ok()) {
                    view! { <hud::Custom id /> }.into_any()
                } else {
                    app.message.set(Some(format!("unknown window {other}")));
                    ().into_any()
                }
            }
        }
    });
}
