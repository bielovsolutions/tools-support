// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

//! The tab on screen: the bar with its name, the page, and how one follows another.

use crate::context::{App, Route, SettingsPage};
use crate::motion::{self, Part};
use crate::pages;
use leptos::prelude::*;
use std::time::Duration;
use ts_core::i18n::tr;

/// Longer than the entrance animation of a page.
const ENTRANCE: Duration = Duration::from_millis(1100);

/// Group and name of a page for the top bar; the home page has its own title.
fn crumbs(route: Route) -> Option<(&'static str, &'static str)> {
    Some(match route {
        Route::Home => return None,
        Route::Overlays => (tr("Инструменты"), tr("Оверлеи")),
        Route::Binds => (tr("Инструменты"), tr("Бинды клавиш")),
        Route::Triggers => (tr("Инструменты"), tr("Триггеры")),
        Route::Tickets => (tr("Работа"), tr("Тикеты")),
        Route::Faq => (tr("Работа"), "FAQ"),
        Route::Team => (tr("Работа"), tr("Команда")),
        Route::Documentation => ("Tools Support", tr("Документация")),
        Route::Settings(SettingsPage::Account) => (tr("Настройки"), tr("Аккаунт")),
        Route::Settings(SettingsPage::Personalization) => (tr("Настройки"), tr("Персонализация")),
        Route::Settings(SettingsPage::Actions) => (tr("Настройки"), tr("Действия")),
        Route::Settings(SettingsPage::Backup) => (tr("Настройки"), tr("Резервное копирование")),
    })
}

/// Order of the pages from the top of the sidebar down.
fn place(route: Route) -> u8 {
    match route {
        Route::Home => 0,
        Route::Overlays => 1,
        Route::Binds => 2,
        Route::Triggers => 3,
        Route::Tickets => 4,
        Route::Faq => 5,
        Route::Team => 6,
        Route::Documentation => 7,
        Route::Settings(SettingsPage::Account) => 8,
        Route::Settings(SettingsPage::Personalization) => 9,
        Route::Settings(SettingsPage::Actions) => 10,
        Route::Settings(SettingsPage::Backup) => 11,
    }
}

fn content(route: Route) -> AnyView {
    match route {
        Route::Home => view! { <pages::Home /> }.into_any(),
        Route::Overlays => view! { <pages::Overlays /> }.into_any(),
        Route::Binds => view! { <pages::Binds /> }.into_any(),
        Route::Triggers => view! { <pages::Triggers /> }.into_any(),
        Route::Tickets => view! { <pages::Tickets /> }.into_any(),
        Route::Faq => view! { <pages::Faq /> }.into_any(),
        Route::Team => view! { <pages::Team /> }.into_any(),
        Route::Documentation => view! { <pages::Documentation /> }.into_any(),
        Route::Settings(page) => view! { <pages::Settings page /> }.into_any(),
    }
}

/// Follows the route. The old page is replaced once its picture has been taken.
#[component]
pub(super) fn CurrentPage() -> impl IntoView {
    let route = App::expect().route;
    let shown = RwSignal::new(route.get_untracked());
    Effect::new(move || {
        if route.get() != shown.get_untracked() {
            // Read again at the time of the change: quick clicks land on the last one.
            motion::swap(Part::Page, move || shown.set(route.get_untracked()));
        }
    });
    // Where the last page sits in the sidebar, to know which way the next one comes.
    let before = StoredValue::new(0);
    let page = move |route: Route| {
        let from = if place(route) < before.get_value() { -1 } else { 1 };
        before.set_value(place(route));
        view! { <Page route from /> }
    };
    // Keyed, so every page gets fresh elements: it starts at the top and animates in.
    view! { <For each=move || [shown.get()] key=|route| *route children=page /> }
}

/// `from` is 1 for a page that comes from below and -1 for one from above.
#[component]
fn Page(route: Route, from: i8) -> impl IntoView {
    // Every visit plays the entrance. The class is dropped afterwards, so later
    // redraws inside the page do not replay it.
    let entering = RwSignal::new(true);
    set_timeout(
        move || {
            let _ = entering.try_set(false);
        },
        ENTRANCE,
    );
    let bar = match crumbs(route) {
        None => view! { <h1>{tr("Главная")}</h1> }.into_any(),
        Some((group, page)) => view! {
            <div class="crumbs"><span>{group}</span><i>"/"</i><b>{page}</b></div>
        }
        .into_any(),
    };
    view! {
        <div
            class="page"
            class:home=route == Route::Home
            class:settings=matches!(route, Route::Settings(_))
            class:enter=move || entering.get()
            style=format!("--from: {from}")
        >
            <div class="topbar" data-tauri-drag-region>{bar}</div>
            <div class="content">{content(route)}</div>
        </div>
    }
}
