// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

//! Ctrl K: pages and frequent actions in one list.

use crate::components::Icon;
use crate::context::{App, Route, SettingsPage};
use crate::icons;
use crate::motion::sink_on_close;
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::json;
use ts_core::i18n::tr;
use ts_core::rules::RuleBook;

#[derive(Clone, Copy, PartialEq)]
enum Run {
    Open(Route),
    AddTicket,
    ReloadTriggers,
    ResetCounterPosition,
}

struct Entry {
    group: &'static str,
    name: &'static str,
    icon: &'static str,
    kind: &'static str,
    run: Run,
}

const fn page(name: &'static str, icon: &'static str, route: Route) -> Entry {
    Entry {
        group: "Разделы#приложения",
        name,
        icon,
        kind: "раздел#приложения",
        run: Run::Open(route),
    }
}

const fn action(name: &'static str, icon: &'static str, run: Run) -> Entry {
    Entry {
        group: "Действия",
        name,
        icon,
        kind: "действие",
        run,
    }
}

const ENTRIES: [Entry; 12] = [
    page("Главная", icons::HOME_15, Route::Home),
    page("Оверлеи", icons::MONITOR_15, Route::Overlays),
    page("Бинды клавиш", icons::COMMAND_15, Route::Binds),
    page("Триггеры", icons::BOLT_15, Route::Triggers),
    page("Тикеты", icons::INBOX_15, Route::Tickets),
    page("FAQ", icons::QUESTION_15, Route::Faq),
    page("Документация", icons::BOOK_15, Route::Documentation),
    page(
        "Настройки",
        icons::SETTINGS_15,
        Route::Settings(SettingsPage::Personalization),
    ),
    page(
        "Резервное копирование",
        icons::CLOUD_15,
        Route::Settings(SettingsPage::Backup),
    ),
    action("Добавить +1 тикет", icons::ADD_15, Run::AddTicket),
    action("Перезагрузить триггеры", icons::REFRESH_15, Run::ReloadTriggers),
    action(
        "Вернуть счётчик на место",
        icons::PIN_15,
        Run::ResetCounterPosition,
    ),
];

/// Rules listed under the pages and actions.
const RULES_SHOWN: usize = 4;

#[component]
pub fn Search(on_close: Callback<()>) -> impl IntoView {
    let app = App::expect();
    let query = RwSignal::new(String::new());
    let selected = RwSignal::new(0usize);
    let book = RwSignal::new(RuleBook::default());
    spawn_local(async move {
        // Without the rules the search still finds pages and actions.
        if let Ok(rules) = crate::ipc::invoke::<RuleBook>("load_rules", json!({})).await {
            book.try_set(rules);
        }
    });
    let rules = Memo::new(move |_| {
        let query = query.get();
        if query.trim().is_empty() {
            return Vec::new();
        }
        book.with(|b| {
            b.search(&query, None, None)
                .into_iter()
                .take(RULES_SHOWN)
                .map(|i| format!("{} {}", b.rules[i].number, b.rules[i].text))
                .collect::<Vec<_>>()
        })
    });
    let found = Memo::new(move |_| {
        let query = query.get().trim().to_lowercase();
        ENTRIES
            .iter()
            .enumerate()
            .filter(|(_, e)| tr(e.name).to_lowercase().contains(&query))
            .map(|(i, _)| i)
            .collect::<Vec<_>>()
    });
    let count = move || found.with(Vec::len) + rules.with(Vec::len);
    let run = move |position: usize| {
        let Some(index) = found.with_untracked(|f| f.get(position).copied()) else {
            // Below the entries come the rules; the FAQ page shows the chosen one.
            let shown = position - found.with_untracked(Vec::len);
            if let Some(text) = rules.with_untracked(|r| r.get(shown).cloned()) {
                let number = text.split(' ').next().unwrap_or_default().to_owned();
                app.faq_query.set(number);
                app.route.set(Route::Faq);
                on_close.run(());
            }
            return;
        };
        match ENTRIES[index].run {
            Run::Open(route) => app.route.set(route),
            Run::AddTicket => app.run("add_tickets", json!({ "delta": 1 })),
            Run::ReloadTriggers => app.run("reload_triggers", json!({})),
            Run::ResetCounterPosition => app.update_settings(|s| s.counter.position = Default::default()),
        }
        on_close.run(());
    };
    let input = NodeRef::<leptos::html::Input>::new();
    Effect::new(move || {
        if let Some(input) = input.get() {
            // Focus fails only when the element is already gone.
            let _ = input.focus();
        }
    });
    let keys = move |event: web_sys::KeyboardEvent| {
        let count = untrack(count);
        match event.key().as_str() {
            "Escape" => on_close.run(()),
            "ArrowDown" if count > 0 => selected.update(|s| *s = (*s + 1) % count),
            "ArrowUp" if count > 0 => selected.update(|s| *s = (*s + count - 1) % count),
            "Enter" => run(selected.get_untracked()),
            _ => return,
        }
        event.prevent_default();
    };
    let results = move || {
        let mut group = "";
        let rows = found
            .get()
            .into_iter()
            .enumerate()
            .map(|(position, index)| {
                let entry = &ENTRIES[index];
                let header = (entry.group != group).then(|| {
                    group = entry.group;
                    view! { <div class="palette-group">{tr(entry.group)}</div> }
                });
                view! {
                    {header}
                    <button
                        type="button"
                        class="palette-row"
                        class:selected=move || selected.get() == position
                        on:mousemove=move |_| selected.set(position)
                        on:click=move |_| run(position)
                    >
                        <Icon svg=entry.icon />
                        <span class="grow">{tr(entry.name)}</span>
                        <span class="t-tertiary">{tr(entry.kind)}</span>
                    </button>
                }
            })
            .collect_view();
        let first = found.with(Vec::len);
        let matched = rules
            .get()
            .into_iter()
            .enumerate()
            .map(|(i, text)| {
                let position = first + i;
                view! {
                    {(i == 0).then(|| view! { <div class="palette-group">{tr("Правила")}</div> })}
                    <button
                        type="button"
                        class="palette-row"
                        class:selected=move || selected.get() == position
                        on:mousemove=move |_| selected.set(position)
                        on:click=move |_| run(position)
                    >
                        <Icon svg=icons::QUESTION_15 />
                        <span class="grow ellipsis">{text}</span>
                        <span class="t-tertiary">"FAQ"</span>
                    </button>
                }
            })
            .collect_view();
        if count() == 0 {
            view! { <div class="palette-empty">{tr("Ничего не нашлось")}</div> }.into_any()
        } else {
            view! { {rows} {matched} }.into_any()
        }
    };
    let dialog = NodeRef::new();
    sink_on_close(dialog);
    view! {
        <div class="scrim" node_ref=dialog on:click=move |_| on_close.run(())>
            <div class="palette" role="dialog" aria-label=tr("Поиск") on:click=|event| event.stop_propagation()>
                <label class="palette-input">
                    <Icon svg=icons::SEARCH_12 />
                    <input
                        node_ref=input
                        class="grow"
                        placeholder=tr("Раздел, действие или правило")
                        on:input=move |ev| {
                            query.set(event_target_value(&ev));
                            selected.set(0);
                        }
                        on:keydown=keys
                    />
                    <span class="kbd">"Esc"</span>
                </label>
                <div class="palette-list">{results}</div>
            </div>
        </div>
    }
}
