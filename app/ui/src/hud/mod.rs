// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

//! What is drawn over other programs. The same views make the previews in the app.

mod counter;
mod custom;
mod menu;

pub use counter::{Counter, CounterModel, CounterView};
use ts_core::i18n::tr;

pub use custom::{Custom, OverlayView, image_url};
pub use menu::Menu;

use crate::ipc;
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::{Value, json};
use ts_core::api::{MOVE_MODE_EVENT, OVERLAY_EVENT};

/// Window that follows the size of its content.
#[component]
fn Fitted(
    /// Read on every change that can resize the content.
    #[prop(into)]
    changes: Signal<()>,
    children: Children,
) -> impl IntoView {
    let node = NodeRef::<leptos::html::Div>::new();
    let moving = RwSignal::new(false);
    ipc::listen(MOVE_MODE_EVENT, move |on: bool| moving.set(on));
    // Switched off: fade out before the window is closed.
    let leaving = RwSignal::new(false);
    let label = ipc::window_label();
    ipc::listen(OVERLAY_EVENT, move |shown: Vec<String>| {
        leaving.set(!shown.contains(&label));
    });
    let fit = move || {
        // After the browser has laid the change out.
        request_animation_frame(move || {
            let Some(node) = node.get_untracked() else { return };
            let rect = node.get_bounding_client_rect();
            let (width, height) = (rect.width().ceil(), rect.height().ceil());
            spawn_local(async move {
                // A window that is closing cannot be resized; nothing to tell the user.
                let _ =
                    ipc::invoke::<Value>("resize_overlay", json!({ "width": width, "height": height })).await;
            });
        });
    };
    Effect::new(move || {
        changes.get();
        moving.get();
        node.get();
        fit();
    });
    view! {
        <div
            class="hud"
            class:moving=move || moving.get()
            class:leaving=move || leaving.get()
            data-tauri-drag-region=move || moving.get().then_some("")
            node_ref=node
            // Pictures change the size after they load.
            on:load:capture=move |_| fit()
        >
            {children()}
            {move || moving.get().then(|| view! { <div class="move-hint"><b>{tr("Enter сохранить")}</b><span>{tr("Esc отмена")}</span></div> })}
        </div>
    }
}
