// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

//! A movable window of the menu.

use super::MenuState;
use crate::components::Icon;
use crate::icons;
use leptos::prelude::*;
use ts_core::i18n::tr;
use ts_core::settings::{MenuLayout, MenuPane};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaneId {
    Tickets,
    Triggers,
    Rules,
    Overlays,
}

impl PaneId {
    pub fn get(self, layout: &MenuLayout) -> MenuPane {
        match self {
            Self::Tickets => layout.tickets,
            Self::Triggers => layout.triggers,
            Self::Rules => layout.rules,
            Self::Overlays => layout.overlays,
        }
    }

    pub fn get_mut(self, layout: &mut MenuLayout) -> &mut MenuPane {
        match self {
            Self::Tickets => &mut layout.tickets,
            Self::Triggers => &mut layout.triggers,
            Self::Rules => &mut layout.rules,
            Self::Overlays => &mut layout.overlays,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Tickets => tr("Тикеты"),
            Self::Triggers => tr("Триггеры"),
            Self::Rules => tr("Правила"),
            Self::Overlays => tr("Оверлеи"),
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            Self::Tickets => icons::INBOX_15,
            Self::Triggers => icons::BOLT_15,
            Self::Rules => icons::QUESTION_15,
            Self::Overlays => icons::LAYERS_15,
        }
    }

    fn resizable(self) -> bool {
        matches!(self, Self::Triggers | Self::Rules)
    }
}

/// Pointer position and the pane's values when a drag started.
type Grab = (i32, i32, i32, i32);

#[component]
pub(super) fn Pane(menu: MenuState, id: PaneId, children: ChildrenFn) -> impl IntoView {
    let pane = Memo::new(move |_| menu.layout.with(|l| id.get(l)));
    let visible = Memo::new(move |_| pane.get().open && (menu.shown.get() || pane.get().pinned));
    // `Some` while dragging; `true` resizes instead of moving.
    let grab = StoredValue::new(None::<(bool, Grab)>);

    let start = move |event: web_sys::PointerEvent, resize: bool| {
        // Header buttons keep their clicks.
        let on_button = event_target::<web_sys::Element>(&event)
            .closest("button")
            .ok()
            .flatten()
            .is_some();
        if event.button() != 0 || on_button {
            return;
        }
        let p = pane.get_untracked();
        let values = if resize {
            (i32::from(p.width), i32::from(p.height))
        } else {
            (p.x, p.y)
        };
        grab.set_value(Some((
            resize,
            (event.client_x(), event.client_y(), values.0, values.1),
        )));
        // Keeps the events coming when the pointer leaves the handle.
        let _ = event_target::<web_sys::Element>(&event).set_pointer_capture(event.pointer_id());
        event.prevent_default();
    };
    let drag = move |event: web_sys::PointerEvent| {
        let Some((resize, (from_x, from_y, x, y))) = grab.get_value() else {
            return;
        };
        let (dx, dy) = (event.client_x() - from_x, event.client_y() - from_y);
        menu.layout.update(|l| {
            let scale = f64::from(l.scale) / 100.0;
            let p = id.get_mut(l);
            if resize {
                // The window is zoomed, its stored size is not.
                let size = |start: i32, delta: i32, min: i32, max: i32| {
                    (start + (f64::from(delta) / scale) as i32).clamp(min, max) as u16
                };
                p.width = size(x, dx, 300, 900);
                p.height = size(y, dy, 240, 900);
            } else {
                let width = window()
                    .inner_width()
                    .ok()
                    .and_then(|v| v.as_f64())
                    .unwrap_or(1920.0) as i32;
                let height = window()
                    .inner_height()
                    .ok()
                    .and_then(|v| v.as_f64())
                    .unwrap_or(1080.0) as i32;
                // Part of the header stays reachable.
                p.x = (x + dx).clamp(80 - i32::from(p.width), (width - 80).max(0));
                p.y = (y + dy).clamp(0, (height - 40).max(0));
                p.placed = true;
            }
        });
    };
    let stop = move |_| {
        if grab.get_value().is_some() {
            grab.set_value(None);
            menu.save();
        }
    };
    let toggle = move |change: fn(&mut MenuPane)| {
        menu.layout.update(|l| change(id.get_mut(l)));
        menu.save();
    };
    let position = move || {
        let p = pane.get();
        // A layout saved on a bigger screen is pulled back into view.
        let width = window()
            .inner_width()
            .ok()
            .and_then(|v| v.as_f64())
            .unwrap_or(1920.0) as i32;
        let height = window()
            .inner_height()
            .ok()
            .and_then(|v| v.as_f64())
            .unwrap_or(1080.0) as i32;
        format!(
            "left:{}px;top:{}px",
            p.x.min(width - 80),
            p.y.clamp(0, (height - 40).max(0))
        )
    };
    view! {
        <Show when=move || visible.get()>
            <div class="pane-at" class:pinned=move || pane.get().pinned style=position>
                <section
                    class="pane"
                    aria-label=id.title()
                    style:zoom=move || format!("{}", f64::from(menu.layout.with(|l| l.scale)) / 100.0)
                    style:width=move || format!("{}px", pane.get().width)
                    style:height=move || (id.resizable() && !pane.get().collapsed).then(|| format!("{}px", pane.get().height))
                >
                    <header on:pointerdown=move |e| start(e, false) on:pointermove=drag on:pointerup=stop on:pointercancel=stop>
                        <Icon svg=id.icon() />
                        <b class="grow">{id.title()}</b>
                        <Show when=move || menu.active.get()>
                            <button type="button" class="icon-btn plain" aria-label=tr("Закрепить") aria-pressed=move || pane.get().pinned.to_string() on:click=move |_| toggle(|p| p.pinned = !p.pinned)>
                                <span class="swap">
                                    <Icon svg=icons::PIN_14 />
                                    <Icon svg=icons::PIN_BOLD_14 />
                                </span>
                            </button>
                            <button type="button" class="icon-btn plain collapse" aria-label=tr("Свернуть") aria-pressed=move || pane.get().collapsed.to_string() on:click=move |_| toggle(|p| p.collapsed = !p.collapsed)>
                                <Icon svg=icons::UP_14 />
                            </button>
                            <button type="button" class="icon-btn plain" aria-label=tr("Закрыть окно") on:click=move |_| toggle(|p| p.open = false)>
                                <Icon svg=icons::CLOSE_12 />
                            </button>
                        </Show>
                    </header>
                    // Hidden, not removed, so a collapsed window keeps its search.
                    <div class="pane-body" class:hidden=move || pane.get().collapsed>{children()}</div>
                    {id.resizable().then(|| view! {
                        <div
                            class="resize"
                            class:hidden=move || pane.get().collapsed || !menu.active.get()
                            on:pointerdown=move |e| start(e, true)
                            on:pointermove=drag
                            on:pointerup=stop
                            on:pointercancel=stop
                        >
                            <i></i><i></i><i></i>
                        </div>
                    })}
                </section>
            </div>
        </Show>
    }
}
