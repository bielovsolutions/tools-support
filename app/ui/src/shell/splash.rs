// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

//! The start screen: only the ghost, then it fades over the app.

use crate::components::Logo;
use leptos::prelude::*;
use std::time::Duration;

/// How long the start screen holds, and how long it takes to fade. The first
/// 400 ms are the empty window arriving, then the mark plays.
const SPLASH: Duration = Duration::from_millis(2100);
const SPLASH_FADE: Duration = Duration::from_millis(380);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    Shown,
    Leaving,
    Gone,
}

/// `on_leaving` runs when it starts to fade, so the app is already there behind it.
#[component]
pub(super) fn Splash(on_leaving: Callback<()>) -> impl IntoView {
    let stage = RwSignal::new(Stage::Shown);
    let leave = move || {
        on_leaving.run(());
        stage.set(Stage::Leaving);
    };
    set_timeout(leave, SPLASH);
    set_timeout(move || stage.set(Stage::Gone), SPLASH + SPLASH_FADE);
    view! {
        <Show when=move || stage.get() != Stage::Gone>
            <div class="splash" class:leaving=move || stage.get() == Stage::Leaving data-tauri-drag-region>
                <Logo />
            </div>
        </Show>
    }
}
