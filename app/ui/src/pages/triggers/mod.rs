// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

//! The triggers page: the full list with editing, and the settings of triggers.

mod duplicates;
mod edit;
mod list;
mod options;

use crate::components::{Icon, PageHead};
use crate::context::App;
use crate::{format, icons, ipc};
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::json;
use ts_core::i18n::{plural, tr, trf};
use ts_core::trigger::{Duplicate, Trigger};

#[derive(Debug, Clone, PartialEq)]
enum Dialog {
    None,
    /// `old` is `None` for a new trigger.
    Edit {
        custom: bool,
        old: Option<Trigger>,
    },
    Delete {
        custom: bool,
        word: String,
    },
    Duplicates(Vec<Duplicate>),
    /// Each with its set: `true` for the user's own.
    DeleteMany(Vec<(bool, String)>),
}

/// Both sets as they are on disk, shared by the list and its dialogs.
#[derive(Clone, Copy)]
struct Sets {
    app: App,
    /// Base and custom.
    data: RwSignal<(Vec<Trigger>, Vec<Trigger>)>,
}

impl Sets {
    fn load(self) {
        spawn_local(async move {
            match ipc::invoke("list_triggers", json!({})).await {
                Ok(loaded) => {
                    self.data.try_set(loaded);
                }
                Err(error) => self.app.message.set(Some(error)),
            }
        });
    }

    fn delete_many(self, items: Vec<(bool, String)>, done: Callback<()>) {
        spawn_local(async move {
            match ipc::invoke::<()>("delete_triggers", json!({ "items": items })).await {
                Ok(()) => {
                    self.load();
                    done.try_run(());
                }
                Err(error) => self.app.message.set(Some(error)),
            }
        });
    }

    /// Adds, changes or deletes one trigger; `done` runs when it was accepted.
    fn edit(self, custom: bool, old: Option<String>, trigger: Option<Trigger>, done: Callback<()>) {
        spawn_local(async move {
            let args = json!({ "custom": custom, "old": old, "trigger": trigger });
            match ipc::invoke::<()>("edit_trigger", args).await {
                Ok(()) => {
                    // A changed answer leaves the counts as they were, so ask.
                    self.load();
                    done.try_run(());
                }
                Err(error) => self.app.message.set(Some(error)),
            }
        });
    }
}

#[component]
pub fn Triggers() -> impl IntoView {
    let app = App::expect();
    let sets = Sets {
        app,
        data: RwSignal::new(Default::default()),
    };
    let info = app.select(|s| s.triggers.clone());
    // Loads at once, and again after a reload or an import.
    Effect::new(move || {
        info.track();
        sets.load();
    });
    let settings = RwSignal::new(false);
    let dialog = RwSignal::new(Dialog::None);
    let close = Callback::new(move |()| dialog.set(Dialog::None));
    let dialogs = move || match dialog.get() {
        Dialog::None => ().into_any(),
        Dialog::Edit { custom, old } => view! { <edit::Edit sets custom old on_close=close /> }.into_any(),
        Dialog::Delete { custom, word } => {
            view! { <edit::Delete sets custom word on_close=close /> }.into_any()
        }
        Dialog::Duplicates(found) => view! { <duplicates::Duplicates found on_close=close /> }.into_any(),
        Dialog::DeleteMany(items) => view! { <edit::DeleteMany sets items on_close=close /> }.into_any(),
    };
    let summary = Signal::derive(move || {
        info.with(|t| {
            let all = (t.base + t.custom) as u64;
            let updated = t.base_updated.map_or_else(String::new, |date| {
                trf!(" · база обновлена {}", format::day_month(date))
            });
            trf!(
                "{} {} · своих {}{}",
                format::number(all),
                plural(all, "триггер|триггера|триггеров"),
                format::number(t.custom as u64),
                updated
            )
        })
    });
    let add = move |_| {
        dialog.set(Dialog::Edit {
            custom: true,
            old: None,
        });
    };
    view! {
        <PageHead title=tr("Триггеры") summary />
        <Show
            when=move || !settings.get()
            fallback=move || view! {
                <div class="toolbar-row">
                    <button type="button" class="btn" on:click=move |_| settings.set(false)>
                        <Icon svg=icons::LEFT_12 />{tr("К списку")}
                    </button>
                </div>
                <options::Settings dialog />
            }
        >
            <list::List sets dialog>
                <button type="button" class="btn" on:click=move |_| settings.set(true)>
                    <Icon svg=icons::SETTINGS_15 />{tr("Настройки")}
                </button>
                <button type="button" class="btn primary" on:click=add>
                    <span class="plus">"+"</span>{tr("Новый триггер")}
                </button>
            </list::List>
        </Show>
        {dialogs}
    }
}

/// The pen and the bin of one row.
#[component]
fn RowButtons(word: String, on_edit: Callback<()>, on_delete: Callback<()>) -> impl IntoView {
    view! {
        <button type="button" class="icon-btn plain" aria-label=trf!("Изменить «{}»", word) title=tr("Изменить") on:click=move |_| on_edit.run(())>
            <Icon svg=icons::PEN_14 />
        </button>
        <button type="button" class="icon-btn plain" aria-label=trf!("Удалить «{}»", word) title=tr("Удалить") on:click=move |_| on_delete.run(())>
            <Icon svg=icons::TRASH_14 />
        </button>
    }
}
