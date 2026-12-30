// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

use crate::components::{Dropdown, Icon};
use crate::context::App;
use crate::{format, icons, ipc};
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::json;
use ts_core::i18n::{tr, trf};
use ts_core::rules::RuleBook;

/// `Правила организаций` → `Организаций`: the tabs are narrow.
fn short(name: &str) -> String {
    let cut = name
        .strip_prefix(tr("Правила "))
        .or_else(|| name.strip_suffix(tr(" правила")))
        .unwrap_or(name);
    let mut chars = cut.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

/// Drawn at once. The book may hold thousands; the search narrows it.
const SHOWN: usize = 200;

#[component]
pub fn Rules(
    /// Turns `true` each time the menu opens.
    #[prop(into)]
    active: Signal<bool>,
) -> impl IntoView {
    let app = App::expect();
    let book = RwSignal::new(RuleBook::default());
    let count = app.select(|s| s.rules);
    Effect::new(move || {
        // An edited rule leaves the count as it was, so every opening reads again.
        count.track();
        active.track();
        spawn_local(async move {
            match ipc::invoke("load_rules", json!({})).await {
                Ok(loaded) => {
                    book.try_set(loaded);
                }
                Err(error) => app.message.set(Some(error)),
            }
        });
    });
    let query = RwSignal::new(String::new());
    let section = RwSignal::new(None::<String>);
    let subsection = RwSignal::new(0usize);
    let subsections = Signal::derive(move || {
        let mut names = vec![tr("Все подразделы").to_owned()];
        let chosen = section.get();
        book.with(|b| {
            let all = b
                .sections
                .iter()
                .filter(|s| chosen.as_ref().is_none_or(|c| *c == s.name));
            names.extend(all.flat_map(|s| s.subsections.clone()));
        });
        names
    });
    let found = Memo::new(move |_| {
        let sub = subsection.get();
        let sub = (sub > 0)
            .then(|| subsections.with(|all| all.get(sub).cloned()))
            .flatten();
        book.with(|b| b.search(&query.get(), section.get().as_deref(), sub.as_deref()))
    });
    let copy = move |number: String, text: String| {
        // The clipboard promise is not awaited: there is nothing to do with a refusal.
        let _ = window()
            .navigator()
            .clipboard()
            .write_text(&format!("{number} {text}"));
        app.message.set(Some(trf!("Пункт {} скопирован", number)));
    };
    let tabs = move || {
        let tab = move |name: Option<String>, text: String| {
            let mine = name.clone();
            view! {
                <button
                    type="button"
                    aria-pressed=move || (section.get() == mine).to_string()
                    on:click=move |_| {
                        subsection.set(0);
                        section.set(name.clone());
                    }
                >
                    {text}
                </button>
            }
        };
        let all = tab(None, tr("Все").to_owned());
        let rest = book
            .with(|b| b.sections.iter().map(|s| s.name.clone()).collect::<Vec<_>>())
            .into_iter()
            .map(|name| tab(Some(name.clone()), short(&name)))
            .collect_view();
        view! { {all} {rest} }
    };
    let rows = move || {
        let shown = found.get();
        if shown.is_empty() {
            return view! { <p class="menu-empty">{tr("Ничего не нашлось")}</p> }.into_any();
        }
        book.with(|b| {
            shown
                .into_iter()
                .take(SHOWN)
                .filter_map(|i| b.rules.get(i).cloned())
                .map(|rule| {
                    let (number, text) = (rule.number.clone(), rule.text.clone());
                    view! {
                        <div class="menu-rule">
                            <button type="button" class="menu-number" title=tr("Скопировать") on:click=move |_| copy(number.clone(), text.clone())>
                                {rule.number.clone()}
                                <Icon svg=icons::COPY_11 />
                            </button>
                            <div>
                                <p>{rule.text.clone()}</p>
                                {(!rule.exception.is_empty()).then(|| view! { <small class="t-warning">{tr("Исключение: ")} {rule.exception.clone()}</small> })}
                                {(!rule.note.is_empty()).then(|| view! { <small class="note-line">{tr("Примечание: ")} {rule.note.clone()}</small> })}
                            </div>
                        </div>
                    }
                })
                .collect_view()
        })
        .into_any()
    };
    let updated = move || {
        book.with(|b| b.updated)
            .map(|d| trf!("Обновлено {}", format::full_date(d)))
    };
    view! {
        <div class="segmented menu-tabs">{tabs}</div>
        <div class="menu-filters">
            <label class="menu-search grow">
                <Icon svg=icons::SEARCH_13 />
                <input class="grow" placeholder=tr("Поиск по правилам") on:input=move |ev| query.set(event_target_value(&ev)) />
            </label>
            <div class="menu-sub">
                <Dropdown options=subsections selected=subsection on_pick=Callback::new(move |i| subsection.set(i)) label=tr("Подраздел") />
            </div>
        </div>
        <div class="menu-status">
            <span>{move || trf!("Найдено: {}", format::number(found.with(Vec::len) as u64))}</span>
            <span>{updated}</span>
        </div>
        <div class="menu-list">{rows}</div>
    }
}
