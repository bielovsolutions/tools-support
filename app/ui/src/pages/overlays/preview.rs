// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

use super::{Selection, store};
use crate::context::App;
use crate::hud::{CounterModel, CounterView, OverlayView};
use crate::pages::clock;
use leptos::prelude::*;
use serde_json::json;
use ts_core::i18n::tr;
use ts_core::overlay::{Anchor, Overlay, Position};

const SLOTS: [(Anchor, &str); 6] = [
    (Anchor::TopLeft, "top left"),
    (Anchor::TopCenter, "top center"),
    (Anchor::TopRight, "top right"),
    (Anchor::BottomLeft, "bottom left"),
    (Anchor::BottomCenter, "bottom center"),
    (Anchor::BottomRight, "bottom right"),
];

/// The desktop without the taskbar, in pixels, and the size of a small overlay
/// window on it. Positions are screen pixels of a window's top left corner.
fn screen_and_window() -> ((f64, f64), (f64, f64)) {
    let ratio = window().device_pixel_ratio();
    let side = |value: Result<i32, _>, fallback: f64| {
        value
            .ok()
            .filter(|v| *v > 0)
            .map_or(fallback, |v| f64::from(v) * ratio)
    };
    let screen = window().screen().map_or((1920.0, 1080.0), |s| {
        (side(s.avail_width(), 1920.0), side(s.avail_height(), 1080.0))
    });
    (screen, (240.0 * ratio, 100.0 * ratio))
}

/// Puts an item as far across and down the preview as its window is on screen.
/// The same share is taken off its own size, so it never leaves the preview.
fn place(x: i32, y: i32) -> String {
    let (screen, own) = screen_and_window();
    let share =
        |at: i32, screen: f64, own: f64| (f64::from(at) * 100.0 / (screen - own).max(1.0)).clamp(0.0, 100.0);
    let (x, y) = (share(x, screen.0, own.0), share(y, screen.1, own.1));
    format!("left:{x:.1}%;top:{y:.1}%;transform:translate(-{x:.1}%,-{y:.1}%)")
}

#[component]
pub fn Preview(selection: RwSignal<Selection>) -> impl IntoView {
    let app = App::expect();
    let today = clock().today;
    let counter = app.select(|s| s.settings.counter);
    let overlays = app.select(|s| s.overlays.clone());
    let model = Memo::new(move |_| CounterModel::current(app, today.get()));
    let counter_view = move || {
        let dimmed = matches!(selection.get(), Selection::Custom(_));
        view! {
            <div class="preview-item" class:dimmed=dimmed>
                <CounterView
                    model
                    style=Signal::derive(move || counter.get().style)
                    opacity=Signal::derive(move || counter.get().opacity)
                />
            </div>
        }
    };
    let note = move |overlay: Overlay| {
        let id = overlay.id;
        let dimmed = matches!(selection.get(), Selection::Custom(other) if other != id);
        let live = Signal::derive(move || {
            overlays
                .with(|all| all.iter().find(|o| o.id == id).cloned())
                .unwrap_or_else(|| overlay.clone())
        });
        view! { <div class="preview-item" class:dimmed=dimmed><OverlayView overlay=live /></div> }
    };
    // Rebuilt only when an item appears, disappears or moves.
    let layout = Memo::new(move |_| {
        let selected = selection.get();
        let counter = counter.get();
        let items = overlays.with(|all| {
            all.iter()
                .filter(|o| o.enabled || selected == Selection::Custom(o.id))
                .map(|o| (o.id, o.position))
                .collect::<Vec<_>>()
        });
        (
            (counter.enabled || selected == Selection::Counter).then_some(counter.position),
            items,
            selected,
        )
    });
    let screen = move || {
        let (counter_at, items, _) = layout.get();
        let find = |id: u32| overlays.with_untracked(|all| all.iter().find(|o| o.id == id).cloned());
        let anchored = SLOTS
            .map(|(anchor, class)| {
                let mine = Position::Anchor(anchor);
                let counter = (counter_at == Some(mine)).then(counter_view);
                let notes = items
                    .iter()
                    .filter(|(_, p)| *p == mine)
                    .filter_map(|(id, _)| find(*id))
                    .map(note)
                    .collect_view();
                view! { <div class=format!("preview-slot {class}")>{counter}{notes}</div> }
            })
            .collect_view();
        let dragged_counter = match counter_at {
            Some(Position::At { x, y }) => {
                Some(view! { <div class="preview-free" style=place(x, y)>{counter_view()}</div> })
            }
            _ => None,
        };
        let dragged = items
            .iter()
            .filter_map(|(id, position)| match position {
                Position::At { x, y } => {
                    Some(view! { <div class="preview-free" style=place(*x, *y)>{find(*id).map(note)}</div> })
                }
                Position::Anchor(_) => None,
            })
            .collect_view();
        view! { <div class="screen-area">{anchored} {dragged_counter} {dragged}</div> }
    };
    view! {
        <section class="card preview">
            <div class="screen-preview">{screen}</div>
        </section>
    }
}

/// Buttons that act on the position of the chosen overlay.
#[component]
pub fn Actions(selection: RwSignal<Selection>) -> impl IntoView {
    let app = App::expect();
    let reset = move |_| match selection.get_untracked() {
        Selection::Custom(id) => store::update(app, id, |o| o.position = Position::Anchor(Anchor::TopLeft)),
        _ => app.update_settings(|s| s.counter.position = Position::default()),
    };
    view! {
        <button type="button" class="btn" on:click=move |_| app.run("set_move_mode", json!({ "on": true, "save": false }))>
            {tr("Переместить на экране")}
        </button>
        <button type="button" class="btn" on:click=reset>{tr("Сбросить позицию")}</button>
    }
}
