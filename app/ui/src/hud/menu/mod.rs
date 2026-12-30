// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

//! The Alt+Z menu over any program: a toolbar and four movable windows.

mod overlays;
mod pane;
mod rules;
mod tickets;
mod triggers;

use crate::components::{Dropdown, Icon, Logo};
use crate::context::App;
use crate::{icons, ipc};
use leptos::ev;
use leptos::prelude::*;
use pane::{Pane, PaneId};
use serde_json::json;
use ts_core::api::MENU_EVENT;
use ts_core::i18n::tr;
use ts_core::keys;
use ts_core::settings::MenuLayout;

const SCALES: [u16; 3] = [75, 100, 125];

#[derive(Clone, Copy)]
struct MenuState {
    app: App,
    layout: RwSignal<MenuLayout>,
    /// `false` while only pinned windows are on screen.
    active: RwSignal<bool>,
    /// Stays `true` a moment longer than `active`, while the menu fades out.
    shown: RwSignal<bool>,
}

const FADE: std::time::Duration = std::time::Duration::from_millis(180);

impl MenuState {
    /// Remembers positions and sizes for the next time.
    fn save(self) {
        let layout = self.layout.get_untracked();
        self.app.update_settings(|s| s.menu = layout);
    }
}

/// `None` while the window has no size yet.
fn screen_size() -> Option<(i32, i32)> {
    let side = |value: Result<wasm_bindgen::JsValue, wasm_bindgen::JsValue>| {
        value.ok()?.as_f64().filter(|v| *v > 0.0)
    };
    Some((
        side(window().inner_width())? as i32,
        side(window().inner_height())? as i32,
    ))
}

#[component]
pub fn Menu() -> impl IntoView {
    let app = App::expect();
    let menu = MenuState {
        app,
        layout: RwSignal::new(MenuLayout::default()),
        active: RwSignal::new(false),
        shown: RwSignal::new(false),
    };
    Effect::new(move || {
        if menu.active.get() {
            menu.shown.set(true);
        } else {
            set_timeout(
                move || {
                    if !menu.active.get_untracked() {
                        menu.shown.set(false);
                    }
                },
                FADE,
            );
        }
    });
    // The window may have been opened before this page could listen.
    leptos::task::spawn_local(async move {
        if let Ok(true) = ipc::invoke::<bool>("menu_active", json!({})).await {
            menu.active.set(true);
        }
    });
    // Follows the settings: this window stays loaded while a backup import or a
    // settings reset can change the saved layout.
    let saved = app.select(|s| s.settings.menu);
    Effect::new(move || {
        if app.ready.get() {
            menu.layout.set(saved.get());
        }
    });
    // Windows opened for the first time are laid out to fit this screen.
    Effect::new(move || {
        let mut layout = menu.layout.get();
        if !menu.active.get() || !app.ready.get() {
            return;
        }
        let Some(screen) = screen_size() else { return };
        if layout.place_new_panes(screen) {
            menu.layout.set(layout);
            menu.save();
        }
    });
    ipc::listen(MENU_EVENT, move |active: bool| menu.active.set(active));
    let escape = window_event_listener(ev::keydown, move |event| {
        if event.key() == "Escape" {
            app.run("close_menu", json!({}));
        }
    });
    on_cleanup(move || escape.remove());

    // Drawn anew in another language.
    let language = app.select(|s| s.settings.language);
    let panes = move || {
        language.track();
        app.ready.get().then(|| {
            view! {
                <Pane menu id=PaneId::Tickets><tickets::Tickets /></Pane>
                <Pane menu id=PaneId::Triggers><triggers::Triggers active=menu.active /></Pane>
                <Pane menu id=PaneId::Rules><rules::Rules active=menu.active /></Pane>
                <Pane menu id=PaneId::Overlays><overlays::Overlays /></Pane>
            }
        })
    };
    let toolbar = Memo::new(move |_| menu.shown.get() && app.ready.get());
    let toast = move || {
        app.message
            .get()
            .map(|text| view! { <div class="menu-toast" role="status">{text}</div> })
    };
    Effect::new(move || {
        let Some(shown) = app.message.get() else { return };
        set_timeout(
            move || {
                // A newer message gets its own full time.
                if app.message.get_untracked().as_ref() == Some(&shown) {
                    app.message.set(None);
                }
            },
            std::time::Duration::from_secs(4),
        );
    });
    view! {
        <div
            class="quick-menu"
            class:active=move || menu.active.get()
            class:leaving=move || menu.shown.get() && !menu.active.get()
        >
            {move || {
                language.track();
                toolbar.get().then(|| view! { <Toolbar menu /> })
            }}
            {panes}
            {toast}
        </div>
    }
}

#[component]
fn Toolbar(menu: MenuState) -> impl IntoView {
    let app = menu.app;
    let tabs = [PaneId::Tickets, PaneId::Triggers, PaneId::Rules, PaneId::Overlays].map(|id| {
        let open = move || menu.layout.with(|l| id.get(l).open);
        view! {
            <button
                type="button"
                class="menu-tab"
                aria-pressed=move || open().to_string()
                on:click=move |_| {
                    menu.layout.update(|l| {
                        let pane = id.get_mut(l);
                        pane.open = !pane.open;
                    });
                    menu.save();
                }
            >
                <Icon svg=id.icon() />
                {id.title()}
            </button>
        }
    });
    let scale = Signal::derive(move || {
        menu.layout
            .with(|l| SCALES.iter().position(|s| *s == l.scale).unwrap_or(1))
    });
    let key = app.select(|s| {
        s.settings
            .hotkeys
            .menu_key
            .map(|k| keys::label(k).replace(" + ", "+"))
    });
    view! {
        <div class="toolbar">
            <Logo />
            {tabs}
            <div class="scale">
                <Dropdown
                    options=Signal::stored(SCALES.map(|s| format!("{s}%")).to_vec())
                    selected=scale
                    label=tr("Масштаб")
                    on_pick=Callback::new(move |i: usize| {
                        menu.layout.update(|l| l.scale = SCALES[i]);
                        menu.save();
                    })
                />
            </div>
            <div class="toolbar-hint">
                {move || key.get().map(|k| view! { <span class="kbd">{k}</span><span>{tr("или")}</span> })}
                <span class="kbd">"Esc"</span>
                <span>{tr("закрыть")}</span>
            </div>
            <button type="button" class="icon-btn close-menu" aria-label=tr("Закрыть меню") on:click=move |_| app.run("close_menu", json!({}))>
                <Icon svg=icons::CLOSE_15 />
            </button>
        </div>
    }
}
