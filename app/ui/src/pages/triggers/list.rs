// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

//! Every trigger of both sets, the user's own first: overview, filters, table.

use super::{Dialog, RowButtons, Sets};
use crate::components::{Dropdown, Icon, SectionHead, Segmented, turns};
use crate::{format, icons};
use leptos::prelude::*;
use std::collections::HashSet;
use ts_core::i18n::{tr, trf};
use ts_core::trigger::{self, Trigger};

#[derive(Clone, PartialEq)]
struct Row {
    custom: bool,
    trigger: Trigger,
}

/// A row as the batch delete names it: its set and its word.
type Key = (bool, String);

/// Source filter, in the order of its buttons.
const ALL: usize = 0;
const BASE: usize = 1;

/// Rows drawn at once: a base set can hold thousands.
const PAGE: usize = 100;
/// Enough to fill the screen. The rest follows once the page has arrived.
const FIRST: usize = 24;
const ARRIVED: std::time::Duration = std::time::Duration::from_millis(900);

#[component]
pub(super) fn List(sets: Sets, dialog: RwSignal<Dialog>, children: Children) -> impl IntoView {
    let query = RwSignal::new(String::new());
    let source = RwSignal::new(ALL);
    let category = RwSignal::new(None::<String>);
    let picked = RwSignal::new(HashSet::<Key>::new());
    let categories = Memo::new(move |_| {
        sets.data.with(|(base, custom)| {
            let mut names: Vec<String> = base
                .iter()
                .chain(custom)
                .filter_map(|t| t.category.clone())
                .collect();
            names.sort();
            names.dedup();
            names
        })
    });
    let rows = Memo::new(move |_| {
        let needle = query.get().trim().to_lowercase();
        // A category that is gone filters nothing.
        let wanted = category.get().filter(|c| categories.with(|all| all.contains(c)));
        sets.data.with(|(base, custom)| {
            let base = base
                .iter()
                .map(|t| (false, t))
                .filter(|_| matches!(source.get(), ALL | BASE));
            let custom = custom.iter().map(|t| (true, t)).filter(|_| source.get() != BASE);
            custom
                .chain(base)
                .filter(|(_, t)| {
                    wanted.as_ref().is_none_or(|c| t.category.as_ref() == Some(c))
                        && (needle.is_empty()
                            || t.word.to_lowercase().contains(&needle)
                            || t.response.to_lowercase().contains(&needle))
                })
                .map(|(custom, trigger)| Row {
                    custom,
                    trigger: trigger.clone(),
                })
                .collect::<Vec<_>>()
        })
    });
    // A row that is filtered out or gone must not be deleted by the button.
    Effect::new(move || {
        let shown: HashSet<Key> =
            rows.with(|r| r.iter().map(|r| (r.custom, r.trigger.word.clone())).collect());
        picked.update(|p| p.retain(|key| shown.contains(key)));
    });

    let limit = RwSignal::new(FIRST);
    set_timeout(
        move || {
            let _ = limit.try_update(|n| *n = PAGE.max(*n));
        },
        ARRIVED,
    );
    // A new search or filter starts from the top again.
    Effect::new(move |previous: Option<()>| {
        query.track();
        source.track();
        category.track();
        if previous.is_some() {
            limit.set(PAGE);
        }
    });
    let turn = turns(move || {
        source.track();
        category.track();
    });
    let category_options = Signal::derive(move || {
        let mut options = vec![tr("Все категории").to_owned()];
        options.extend(categories.get());
        options
    });
    let category_index = Signal::derive(move || {
        category
            .get()
            .and_then(|c| categories.with(|all| all.iter().position(|name| *name == c)))
            .map_or(0, |i| i + 1)
    });
    let pick_category = Callback::new(move |index: usize| {
        category.set(
            index
                .checked_sub(1)
                .and_then(|i| categories.with_untracked(|all| all.get(i).cloned())),
        );
    });
    let total = move || sets.data.with(|(base, custom)| base.len() + custom.len());
    let delete_picked = move |_| {
        let items = picked.with_untracked(|p| p.iter().cloned().collect());
        dialog.set(Dialog::DeleteMany(items));
    };
    let all_picked = move || {
        let count = rows.with(Vec::len);
        count > 0 && picked.with(HashSet::len) == count
    };
    let pick_all = move |_| {
        if all_picked() {
            picked.set(HashSet::new());
        } else {
            picked
                .set(rows.with_untracked(|r| r.iter().map(|r| (r.custom, r.trigger.word.clone())).collect()));
        }
    };

    let row = move |row: Row| {
        let Row { custom, trigger } = row;
        let word = trigger.word.clone();
        let key: Key = (custom, word.clone());
        let checked = {
            let key = key.clone();
            Memo::new(move |_| picked.with(|p| p.contains(&key)))
        };
        let toggle = move |_| {
            picked.update(|p| {
                if !p.remove(&key) {
                    p.insert(key.clone());
                }
            });
        };
        let edit = {
            let trigger = trigger.clone();
            Callback::new(move |()| {
                dialog.set(Dialog::Edit {
                    custom,
                    old: Some(trigger.clone()),
                });
            })
        };
        let delete = {
            let word = word.clone();
            Callback::new(move |()| {
                dialog.set(Dialog::Delete {
                    custom,
                    word: word.clone(),
                });
            })
        };
        view! {
            <div class="tr" class:selected=move || checked.get()>
                <button type="button" class="tick" role="checkbox" aria-label=trf!("Выбрать «{}»", word) aria-checked=move || checked.get().to_string() on:click=toggle>
                    <span class="check"><Icon svg=icons::CHECK_10 /></span>
                </button>
                <button type="button" class="open two" on:click=move |_| edit.run(())>
                    <b class="ellipsis">{trigger.word.clone()}</b>
                    <small class="ellipsis">{trigger.category.clone().unwrap_or_else(|| tr("Без категории").to_owned())}</small>
                </button>
                <button type="button" class="open ellipsis muted" tabindex="-1" on:click=move |_| edit.run(())>
                    {trigger::to_lines(&trigger.response)}
                </button>
                <span><span class="tag" class:own=custom>{if custom { tr("Свой") } else { tr("Базовый") }}</span></span>
                <div class="row-actions">
                    <RowButtons word on_edit=edit on_delete=delete />
                </div>
            </div>
        }
    };
    let empty = move || {
        rows.with(Vec::is_empty).then(|| {
            let text = if total() == 0 {
                tr("Триггеров пока нет. Нажмите «Новый триггер» или загрузите базовый набор в «Настройках».")
            } else {
                tr("Ничего не нашлось. Проверьте запрос или фильтры.")
            };
            view! { <p class="table-empty">{text}</p> }
        })
    };
    view! {
        <div class="toolbar-row">
            <Segmented options=vec![tr("Все"), tr("Базовые"), tr("Свои")] selected=source on_pick=Callback::new(move |i| source.set(i)) />
            <label class="search-field">
                <Icon svg=icons::SEARCH_12 />
                <input class="grow" placeholder=tr("Триггер или команда") on:input=move |ev| query.set(event_target_value(&ev)) />
            </label>
            <div class="filter">
                <Dropdown options=category_options selected=category_index on_pick=pick_category label=tr("Категория") />
            </div>
            <span class="grow"></span>
            {children()}
        </div>
        <SectionHead
            title=tr("Все триггеры")
            meta=Signal::derive(move || trf!("найдено {} из {}", format::number(rows.with(Vec::len) as u64), format::number(total() as u64)))
        >
            {move || {
                let count = picked.with(HashSet::len);
                (count > 0).then(|| view! {
                    <button type="button" class="btn danger small" on:click=delete_picked>
                        <Icon svg=icons::TRASH_14 />{trf!("Удалить выбранные: {}", format::number(count as u64))}
                    </button>
                })
            }}
        </SectionHead>
        <div class="stage" class:turn-a=move || turn.get() % 2 == 1 class:turn-b=move || { turn.get() > 0 && turn.get() % 2 == 0 } class:held=move || source.get() != ALL || category.with(Option::is_some) || !query.with(String::is_empty)>
        <section class="card table trigger-table">
            <div class="tr th">
                <button type="button" class="tick" role="checkbox" aria-label=tr("Выбрать все") aria-checked=move || all_picked().to_string() on:click=pick_all>
                    <span class="check"><Icon svg=icons::CHECK_10 /></span>
                </button>
                <span>{tr("Триггер")}</span>
                <span>{tr("Команда#триггера")}</span>
                <span>{tr("Набор")}</span>
                <span></span>
            </div>
            <For
                each=move || rows.with(|r| r.iter().take(limit.get()).cloned().collect::<Vec<_>>())
                // Everything shown is part of the key, so a changed row is redrawn.
                key=|r| (r.custom, r.trigger.word.clone(), r.trigger.response.clone(), r.trigger.category.clone())
                children=row
            />
            {empty}
            {move || (rows.with(Vec::len) > limit.get()).then(|| view! {
                <button type="button" class="table-more" on:click=move |_| limit.update(|n| *n += PAGE)>{tr("Показать ещё")}</button>
            })}
        </section>
        </div>
    }
}
