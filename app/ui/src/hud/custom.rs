// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

use super::Fitted;
use crate::context::App;
use crate::ipc;
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::json;
use ts_core::overlay::{Background, Content, Overlay};

/// The picture of an image overlay as a `data:` URL.
pub fn image_url(file: Memo<String>) -> RwSignal<String> {
    let url = RwSignal::new(String::new());
    Effect::new(move || {
        let name = file.get();
        url.set(String::new());
        if name.is_empty() {
            return;
        }
        spawn_local(async move {
            // A missing picture shows as its file name, which says enough.
            if let Ok(data) = ipc::invoke::<String>("overlay_image", json!({ "file": name })).await {
                url.try_set(data);
            }
        });
    });
    url
}

#[component]
pub fn OverlayView(#[prop(into)] overlay: Signal<Overlay>) -> impl IntoView {
    let file = Memo::new(move |_| {
        overlay.with(|o| match &o.content {
            Content::Image { file, .. } => file.clone(),
            Content::Text { .. } => String::new(),
        })
    });
    let url = image_url(file);
    let zoom = move || {
        overlay.with(|o| {
            let percent = match &o.content {
                Content::Text { size, .. } => size.percent(),
                Content::Image { scale, .. } => *scale,
            };
            format!("{}", f64::from(percent) / 100.0)
        })
    };
    let background = move || {
        overlay.with(|o| match o.background {
            Background::Standard => "standard",
            Background::Translucent => "translucent",
            Background::None => "none",
        })
    };
    let body = move || {
        overlay.with(|o| match &o.content {
            Content::Text { text, .. } => view! {
                <b>{o.name.clone()}</b>
                <p>{text.clone()}</p>
            }
            .into_any(),
            Content::Image { .. } => {
                let name = o.name.clone();
                view! {
                    {move || {
                        if url.with(String::is_empty) {
                            view! { <b>{name.clone()}</b> }.into_any()
                        } else {
                            view! { <img src=move || url.get() alt=name.clone() draggable="false" /> }.into_any()
                        }
                    }}
                }
                .into_any()
            }
        })
    };
    view! {
        <div
            class=move || format!("hud-panel note {}", background())
            class:picture=move || !file.with(String::is_empty)
            style:zoom=zoom
            style:--zoom=zoom
            style:--panel=move || format!("{}%", overlay.with(|o| o.opacity))
        >
            {body}
        </div>
    }
}

/// One of the user's overlays in its own window.
#[component]
pub fn Custom(id: u32) -> impl IntoView {
    let app = App::expect();
    let overlay = app.select(move |s| s.overlays.iter().find(|o| o.id == id).cloned());
    let changes = Signal::derive(move || overlay.track());
    view! {
        <Fitted changes>
            {move || {
                overlay.get().map(|current| {
                    let live = Signal::derive(move || overlay.get().unwrap_or_else(|| current.clone()));
                    view! { <OverlayView overlay=live /> }
                })
            }}
        </Fitted>
    }
}
