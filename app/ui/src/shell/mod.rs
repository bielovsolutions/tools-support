// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

//! The main window: sidebar, title area and the current page.

mod bounce;
mod page;
mod search;
mod sidebar;
mod splash;

use crate::components::Icon;
use crate::context::{App, Route};
use crate::motion::{self, Part};
use crate::{icons, ipc, pages};
use leptos::ev;
use leptos::prelude::*;
use page::CurrentPage;
use sidebar::Sidebar;
use splash::Splash;
use ts_core::i18n::tr;
use ts_core::settings::GUIDE_VERSION;

/// What fills the window.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Screen {
    /// Before the start screen has gone and the data is loaded.
    Empty,
    Login,
    Onboarding,
    App,
}

/// How long a message stays on screen.
const TOAST_MS: u64 = 6000;

#[component]
pub fn MainWindow() -> impl IntoView {
    let app = App::expect();
    let searching = RwSignal::new(false);
    let shortcut = window_event_listener(ev::keydown, move |event| {
        if event.ctrl_key() && event.code() == "KeyK" {
            event.prevent_default();
            searching.set(true);
        }
    });
    on_cleanup(move || shortcut.remove());
    bounce::install();

    let started = RwSignal::new(false);
    let signed_in = app.select(|s| s.account.is_some());
    let onboarding = app.select(|s| s.settings.guide < GUIDE_VERSION);
    let wanted = Memo::new(move |_| {
        if !started.get() || !app.ready.get() {
            Screen::Empty
        } else if !signed_in.get() {
            Screen::Login
        } else if onboarding.get() {
            Screen::Onboarding
        } else {
            Screen::App
        }
    });
    // Another language draws the screen anew, with the same dissolve.
    let language = app.select(|s| s.settings.language);
    let shown = RwSignal::new((Screen::Empty, language.get_untracked()));
    Effect::new(move || {
        let (next, language) = (wanted.get(), language.get());
        let change = move || {
            if next == Screen::Login {
                // Nothing of the last session stays open behind the sign-in screen.
                searching.set(false);
                app.guide.set(None);
            }
            if shown.get_untracked().0 == Screen::Login && next != Screen::Login {
                app.route.set(Route::Home);
            }
            shown.set((next, language));
        };
        if shown.get_untracked().0 == Screen::Empty {
            change();
        } else {
            motion::swap(Part::Screen, change);
        }
    });
    let screen = move || match shown.get().0 {
        Screen::Empty => ().into_any(),
        Screen::Login => view! { <pages::Login /> }.into_any(),
        Screen::Onboarding => view! { <pages::Onboarding /> }.into_any(),
        Screen::App => view! {
            <Sidebar searching />
            <main class="main"><CurrentPage /></main>
        }
        .into_any(),
    };
    // Over the app, and only over it.
    let above = move || {
        (shown.get().0 == Screen::App).then(|| {
            view! {
                {move || searching.get().then(|| view! {
                    <search::Search on_close=Callback::new(move |()| searching.set(false)) />
                })}
                <pages::Tour />
            }
        })
    };
    view! {
        <div class="window">
            <div class="screen">{screen}</div>
            {move || {
                shown.track();
                view! { <Controls /> }
            }}
            {above}
            <Splash on_leaving=Callback::new(move |()| started.set(true)) />
        </div>
        <Toast />
    }
}

#[component]
fn Controls() -> impl IntoView {
    view! {
        <div class="window-controls">
            <button type="button" aria-label=tr("Свернуть") on:click=move |_| ipc::minimize_window()>
                <svg width="10" height="1" viewBox="0 0 10 1"><rect width="10" height="1" fill="currentColor" /></svg>
            </button>
            <button type="button" class="close" aria-label=tr("Закрыть в трей") on:click=move |_| ipc::close_window()>
                <Icon svg=icons::GLYPH_10 />
            </button>
        </div>
    }
}

#[component]
fn Toast() -> impl IntoView {
    let app = App::expect();
    Effect::new(move || {
        let Some(shown) = app.message.get() else { return };
        set_timeout(
            move || {
                // A newer message gets its own full time.
                if app.message.get_untracked().as_ref() == Some(&shown) {
                    app.message.set(None);
                }
            },
            std::time::Duration::from_millis(TOAST_MS),
        );
    });
    move || {
        app.message.get().map(|text| {
            view! {
                <div class="toast" role="status">
                    <span>{text}</span>
                    <button type="button" class="icon-btn plain" aria-label=tr("Скрыть") on:click=move |_| app.message.set(None)>
                        <Icon svg=icons::CLOSE_12 />
                    </button>
                </div>
            }
        })
    }
}
