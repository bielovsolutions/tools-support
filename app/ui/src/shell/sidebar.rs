// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

use crate::components::{Icon, Logo, Switch};
use crate::context::{App, Route, SettingsPage};
use crate::{format, icons};
use leptos::prelude::*;
use ts_core::i18n::tr;
use ts_core::settings::Page;

struct Item {
    route: Route,
    name: &'static str,
    icon: &'static str,
    selected_icon: &'static str,
    /// Set for the pages the user may hide.
    page: Option<Page>,
}

const fn item(
    route: Route,
    name: &'static str,
    icon: &'static str,
    selected_icon: &'static str,
    page: Option<Page>,
) -> Item {
    Item {
        route,
        name,
        icon,
        selected_icon,
        page,
    }
}

const HOME: [Item; 1] = [item(
    Route::Home,
    "Главная",
    icons::HOME_15,
    icons::HOME_BOLD_15,
    None,
)];
const TOOLS: [Item; 3] = [
    item(
        Route::Overlays,
        "Оверлеи",
        icons::MONITOR_15,
        icons::MONITOR_BOLD_15,
        Some(Page::Overlays),
    ),
    item(
        Route::Binds,
        "Бинды клавиш",
        icons::COMMAND_15,
        icons::COMMAND_BOLD_15,
        Some(Page::Binds),
    ),
    item(
        Route::Triggers,
        "Триггеры",
        icons::BOLT_15,
        icons::BOLT_BOLD_15,
        Some(Page::Triggers),
    ),
];
const WORK: [Item; 3] = [
    item(
        Route::Tickets,
        "Тикеты",
        icons::INBOX_15,
        icons::INBOX_BOLD_15,
        Some(Page::Tickets),
    ),
    item(
        Route::Faq,
        "FAQ",
        icons::QUESTION_15,
        icons::QUESTION_BOLD_15,
        Some(Page::Faq),
    ),
    item(Route::Team, "Команда", icons::TEAM_15, icons::TEAM_BOLD_15, None),
];
const FOOT: [Item; 2] = [
    item(
        Route::Documentation,
        "Документация",
        icons::BOOK_15,
        icons::BOOK_BOLD_15,
        Some(Page::Documentation),
    ),
    item(
        Route::Settings(SettingsPage::Personalization),
        "Настройки",
        icons::SETTINGS_15,
        icons::SETTINGS_15,
        None,
    ),
];
const SETTINGS: [Item; 4] = [
    item(
        Route::Settings(SettingsPage::Account),
        "Аккаунт",
        icons::USER_15,
        icons::USER_BOLD_15,
        None,
    ),
    item(
        Route::Settings(SettingsPage::Personalization),
        "Персонализация",
        icons::TUNING_15,
        icons::TUNING_BOLD_15,
        None,
    ),
    item(
        Route::Settings(SettingsPage::Actions),
        "Действия",
        icons::FOLDER_15,
        icons::FOLDER_BOLD_15,
        None,
    ),
    item(
        Route::Settings(SettingsPage::Backup),
        "Резервное копирование",
        icons::CLOUD_15,
        icons::CLOUD_BOLD_15,
        None,
    ),
];

#[component]
pub fn Sidebar(searching: RwSignal<bool>) -> impl IntoView {
    let app = App::expect();
    let collapsed = app.select(|s| s.settings.sidebar_collapsed);
    let hidden = app.select(|s| s.settings.hidden_pages.clone());
    let in_settings = Memo::new(move |_| matches!(app.route.get(), Route::Settings(_)));
    let triggers = app.select(|s| s.triggers.base + s.triggers.custom);
    let counter = app.select(|s| s.settings.counter.enabled);
    let rules = app.select(|s| s.rules);

    let nav_items = move |items: &'static [Item]| {
        items
            .iter()
            .map(|entry| {
                let shown = move || entry.page.is_none_or(|p| !hidden.with(|h| h.contains(&p)));
                let selected = move || app.route.get() == entry.route;
                let count = move || match entry.route {
                    Route::Triggers if triggers.get() > 0 => Some(format::number(triggers.get() as u64)),
                    Route::Faq if rules.get() > 0 => Some(format::number(rules.get() as u64)),
                    _ => None,
                };
                let toured = move || {
                    matches!(
                        (app.guide.get(), entry.route),
                        (Some(0), Route::Triggers) | (Some(1), Route::Tickets)
                    )
                };
                move || {
                    shown().then(|| {
                        view! {
                            <button
                                type="button"
                                class="nav-item"
                                class:spotlight=toured
                                title=move || collapsed.get().then_some(tr(entry.name))
                                aria-label=tr(entry.name)
                                aria-current=move || selected().then_some("page")
                                on:click=move |_| app.route.set(entry.route)
                            >
                                // Both stay in the page, so the change can be animated.
                                <span class="swap">
                                    <Icon svg=entry.icon />
                                    <Icon svg=entry.selected_icon />
                                </span>
                                <span class="name">{tr(entry.name)}</span>
                                <span class="count">{count}</span>
                            </button>
                        }
                    })
                }
            })
            .collect_view()
    };
    let group = move |label: &'static str, items: &'static [Item]| {
        view! {
            <div class="nav-group">
                <div class="nav-label">{label}</div>
                {nav_items(items)}
            </div>
        }
    };

    let collapse = move || app.update_settings(|s| s.sidebar_collapsed = !s.sidebar_collapsed);
    let menu = move || {
        if in_settings.get() {
            view! {
                <button type="button" class="nav-item nav-back" title=tr("Назад") on:click=move |_| app.route.set(Route::Home)>
                    <Icon svg=icons::LEFT_12 />
                    <span class="name">{tr("Назад")}</span>
                </button>
                <nav class="nav">{group(tr("Настройки"), &SETTINGS)}</nav>
            }
            .into_any()
        } else {
            view! {
                <button type="button" class="search-button" title=tr("Поиск (Ctrl K)") on:click=move |_| searching.set(true)>
                    <Icon svg=icons::SEARCH_12 />
                    <span class="grow">{tr("Поиск")}</span>
                    <span class="kbd">"Ctrl K"</span>
                </button>
                <nav class="nav">
                    <div class="nav-group">{nav_items(&HOME)}</div>
                    {group(tr("Инструменты"), &TOOLS)}
                    {group(tr("Работа"), &WORK)}
                </nav>
            }
            .into_any()
        }
    };

    // Moves of the highlight, to play its motion again each time.
    let hops = RwSignal::new(0u32);
    let travelling = RwSignal::new(false);
    Effect::new(move |previous: Option<Route>| {
        let route = app.route.get();
        if previous.is_some_and(|p| p != route) {
            hops.update(|n| *n = n.wrapping_add(1));
            travelling.set(true);
        }
        route
    });
    // Where the pointer is over the highlight, for the light that follows it.
    let glide = NodeRef::<leptos::html::Span>::new();
    let pointer = RwSignal::new((0.0, 0.0));
    let follow = move |event: leptos::ev::PointerEvent| {
        if let Some(glide) = glide.get_untracked() {
            let at = glide.get_bounding_client_rect();
            pointer.set((
                f64::from(event.client_x()) - at.left(),
                f64::from(event.client_y()) - at.top(),
            ));
        }
    };

    let toggle_counter = Callback::new(move |on| app.update_settings(|s| s.counter.enabled = on));
    let bottom = move || {
        (!in_settings.get()).then(|| {
            view! {
                <div class="quick-toggle" class:spotlight=move || app.guide.get() == Some(2) title=move || collapsed.get().then_some(tr("Оверлей счётчика"))>
                    <div class="grow">
                        <div class="title">{tr("Оверлей счётчика")}</div>
                        <div class="hint">{tr("Поверх всех окон")}</div>
                    </div>
                    <Switch checked=counter on_change=toggle_counter label=tr("Оверлей счётчика") />
                </div>
                <div class="sidebar-foot">{nav_items(&FOOT)}</div>
            }
        })
    };

    view! {
        <aside class="sidebar" class:collapsed=move || collapsed.get() on:pointermove=follow>
            // Behind the tabs; CSS keeps it on the chosen one.
            <span
                class="nav-glide"
                aria-hidden="true"
                node_ref=glide
                class:hop-a=move || { hops.get() % 2 == 1 }
                class:hop-b=move || { hops.get() > 0 && hops.get().is_multiple_of(2) }
                class:travel=move || travelling.get()
                on:animationend=move |_| travelling.set(false)
                style:--mx=move || format!("{:.0}px", pointer.get().0)
                style:--my=move || format!("{:.0}px", pointer.get().1)
            >
                <i class="flow"></i>
            </span>
            <div class="brand" data-tauri-drag-region>
                <button type="button" class="logo-home" aria-label=tr("На главную") title=tr("На главную") on:click=move |_| app.route.set(Route::Home)>
                    <Logo />
                </button>
                <span>"Tools Support"</span>
                <button type="button" class="icon-btn" aria-label=tr("Свернуть панель") on:click=move |_| collapse()>
                    <Icon svg=icons::SIDEBAR_15 />
                </button>
            </div>
            <button type="button" class="nav-item expand" title=tr("Развернуть панель") aria-label=tr("Развернуть панель") on:click=move |_| collapse()>
                <Icon svg=icons::SIDEBAR_15 />
            </button>
            {menu}
            <div class="sidebar-bottom">
                {bottom}
            </div>
        </aside>
    }
}
