// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

use crate::components::{Icon, Segmented};
use crate::context::App;
use crate::{format, icons, ipc};
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::json;
use ts_core::i18n::tr;
use ts_core::trigger::{self, Trigger};

/// The list scrolls; typing narrows it long before this many.
const SHOWN: usize = 100;

#[component]
pub fn Triggers(
    /// Turns `true` each time the menu opens.
    #[prop(into)]
    active: Signal<bool>,
) -> impl IntoView {
    let app = App::expect();
    let search = NodeRef::<leptos::html::Input>::new();
    // Ready to type as soon as the menu is there. `autofocus` works only once per
    // page, and this page stays loaded.
    Effect::new(move || {
        let (true, Some(input)) = (active.get(), search.get()) else {
            return;
        };
        set_timeout(
            move || {
                // A window already gone cannot take the focus; nothing to report.
                let _ = input.focus();
                input.select();
            },
            std::time::Duration::from_millis(50),
        );
    });
    let sets = RwSignal::new((Vec::<Trigger>::new(), Vec::<Trigger>::new()));
    let info = app.select(|s| (s.triggers.base, s.triggers.custom));
    // Read again when the files changed, and on every opening: an edited answer
    // leaves the counts as they were.
    Effect::new(move || {
        info.track();
        if !active.get() && sets.with_untracked(|(base, custom)| !base.is_empty() || !custom.is_empty()) {
            return;
        }
        spawn_local(async move {
            match ipc::invoke("list_triggers", json!({})).await {
                Ok(loaded) => {
                    sets.try_set(loaded);
                }
                Err(error) => app.message.set(Some(error)),
            }
        });
    });
    let query = RwSignal::new(String::new());
    let source = RwSignal::new(0usize);
    let selected = RwSignal::new(0usize);
    // Matching rows as `(trigger, is custom)`, and how many matched in all.
    let found = Memo::new(move |_| {
        let needle = query.get().trim().to_lowercase();
        sets.with(|(base, custom)| {
            let base = base.iter().map(|t| (t, false)).filter(|_| source.get() != 2);
            let custom = custom.iter().map(|t| (t, true)).filter(|_| source.get() != 1);
            let mut rows = Vec::new();
            let mut total = 0;
            for (t, own) in base.chain(custom) {
                if needle.is_empty()
                    || t.word.to_lowercase().contains(&needle)
                    || t.response.to_lowercase().contains(&needle)
                {
                    total += 1;
                    // Words that start with the query come first.
                    let rank = usize::from(!t.word.to_lowercase().starts_with(&needle));
                    rows.push((rank, t, own));
                }
            }
            rows.sort_by_key(|(rank, ..)| *rank);
            let rows: Vec<(Trigger, bool)> = rows
                .into_iter()
                .take(SHOWN)
                .map(|(_, t, own)| (t.clone(), own))
                .collect();
            (rows, total)
        })
    });
    let insert = move |index: usize| {
        if let Some((trigger, custom)) = found.with_untracked(|(rows, _)| rows.get(index).cloned()) {
            app.run(
                "insert_trigger",
                json!({ "word": trigger.word, "custom": custom }),
            );
        }
    };
    let keys = move |event: web_sys::KeyboardEvent| {
        let count = found.with_untracked(|(rows, _)| rows.len());
        match event.key().as_str() {
            "ArrowDown" if count > 0 => selected.update(|s| *s = (*s + 1) % count),
            "ArrowUp" if count > 0 => selected.update(|s| *s = (*s + count - 1) % count),
            "Enter" => insert(selected.get_untracked()),
            _ => return,
        }
        event.prevent_default();
        if let Ok(Some(row)) =
            document().query_selector(&format!("#menu-trigger-{}", selected.get_untracked()))
        {
            let options = web_sys::ScrollIntoViewOptions::new();
            options.set_block(web_sys::ScrollLogicalPosition::Nearest);
            row.scroll_into_view_with_scroll_into_view_options(&options);
        }
    };
    let rows = move || {
        found.with(|(rows, _)| {
            rows.iter()
                .enumerate()
                .map(|(i, (t, own))| {
                    let own = *own;
                    view! {
                        <button
                            type="button"
                            id=format!("menu-trigger-{i}")
                            class="menu-row"
                            class:selected=move || selected.get() == i
                            on:click=move |_| insert(i)
                        >
                            <b class="ellipsis">{t.word.clone()}</b>
                            <span class="ellipsis grow">{trigger::to_lines(&t.response)}</span>
                            {move || if selected.get() == i {
                                view! { <span class="kbd">"Enter"</span> }.into_any()
                            } else {
                                view! { <small class:own=own>{if own { tr("Свой") } else { tr("Базовый") }}</small> }.into_any()
                            }}
                        </button>
                    }
                })
                .collect_view()
        })
    };
    view! {
        <label class="menu-search">
            <Icon svg=icons::SEARCH_13 />
            <input
                class="grow"
                placeholder=tr("Триггер или команда")
                node_ref=search
                on:input=move |ev| {
                    query.set(event_target_value(&ev));
                    selected.set(0);
                }
                on:keydown=keys
            />
        </label>
        <Segmented
            options=vec![tr("Все"), tr("Базовые"), tr("Свои")]
            selected=source
            on_pick=Callback::new(move |i| {
                source.set(i);
                selected.set(0);
            })
        />
        <div class="menu-list">{rows}</div>
        <div class="menu-foot">
            <span>{tr("↑↓ выбор · Enter вставить и закрыть меню")}</span>
            <span>{move || format::number(found.with(|(_, total)| *total) as u64)}</span>
        </div>
    }
}
