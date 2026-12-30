// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

use super::Row;
use crate::components::{Icon, Modal, PageHead, SectionHead};
use crate::context::App;
use crate::{format, icons, ipc};
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::json;
use ts_core::backup::{Info, Parts};
use ts_core::i18n::{plural, tr, trf};

#[derive(Debug, Clone, PartialEq)]
enum Dialog {
    None,
    Export,
    Import(Info),
}

/// One checkbox per part of a backup.
type Choices = [(&'static str, RwSignal<bool>); 6];

const NAMES: [&str; 6] = [
    "Настройки приложения",
    "Бинды клавиш",
    "Свои триггеры",
    "Оверлеи",
    "Тикеты и нормы",
    "Правила",
];

fn choices(parts: Parts) -> Choices {
    let on = [
        parts.settings,
        parts.hotkeys,
        parts.triggers,
        parts.overlays,
        parts.tickets,
        parts.rules,
    ];
    std::array::from_fn(|i| (tr(NAMES[i]), RwSignal::new(on[i])))
}

fn chosen(choices: &Choices) -> Parts {
    let [settings, hotkeys, triggers, overlays, tickets, rules] = choices.map(|(_, on)| on.get());
    Parts {
        settings,
        hotkeys,
        triggers,
        overlays,
        tickets,
        rules,
    }
}

fn none(choices: &Choices) -> bool {
    choices.iter().all(|(_, on)| !on.get())
}

#[component]
pub fn Backup() -> impl IntoView {
    let app = App::expect();
    let dialog = RwSignal::new(Dialog::None);
    let close = Callback::new(move |()| dialog.set(Dialog::None));
    let pick = move |_| {
        spawn_local(async move {
            match ipc::invoke::<Option<Info>>("pick_backup", json!({})).await {
                Ok(Some(info)) => dialog.set(Dialog::Import(info)),
                Ok(None) => {}
                Err(error) => app.message.set(Some(error)),
            }
        });
    };
    let dialogs = move || match dialog.get() {
        Dialog::None => ().into_any(),
        Dialog::Export => view! { <Export on_close=close /> }.into_any(),
        Dialog::Import(info) => view! { <Import info on_close=close /> }.into_any(),
    };
    view! {
        <PageHead title=tr("Резервное копирование") summary=Signal::stored(tr("Перенос настроек на другой компьютер").to_owned()) />
        <SectionHead title=tr("Файл копии") meta=tr("вы сами выбираете, какие разделы в него войдут") />
        <Row title=tr("Экспорт настроек") text=Signal::stored(tr("Сохранит выбранные разделы в файл резервной копии").to_owned())>
            <button type="button" class="btn slim" on:click=move |_| dialog.set(Dialog::Export)>{tr("Экспортировать")}</button>
        </Row>
        <Row title=tr("Импорт настроек") text=Signal::stored(tr("Восстановит настройки из файла резервной копии").to_owned())>
            <button type="button" class="btn slim" on:click=pick>{tr("Импортировать")}</button>
        </Row>
        {dialogs}
    }
}

/// The checkbox list; `notes` are shown on the right of each line.
fn list(choices: Choices, shown: [bool; 6], notes: [String; 6]) -> impl IntoView {
    choices
        .into_iter()
        .zip(shown)
        .zip(notes)
        .filter(|((_, shown), _)| *shown)
        .map(|(((name, on), _), note)| {
            view! {
                <button type="button" class="check-row" role="checkbox" aria-checked=move || on.get().to_string() on:click=move |_| on.update(|v| *v = !*v)>
                    <span class="check"><Icon svg=icons::CHECK_10 /></span>
                    <span class="grow">{name}</span>
                    <small>{note}</small>
                </button>
            }
        })
        .collect_view()
}

#[component]
fn Export(on_close: Callback<()>) -> impl IntoView {
    let app = App::expect();
    let choices = choices(Parts::ALL);
    let notes = app.state.with_untracked(|s| {
        let keys = &s.settings.hotkeys;
        let binds = [keys.ticket_add, keys.ticket_remove, keys.menu_key]
            .into_iter()
            .flatten()
            .count() as u64;
        let days = s.ledger.days_recorded() as u64;
        [
            String::new(),
            format!("{binds} {}", plural(binds, "действие|действия|действий")),
            format::number(s.triggers.custom as u64),
            format::number(s.overlays.len() as u64),
            format!("{days} {}", plural(days, "день|дня|дней")),
            format::number(s.rules as u64),
        ]
    });
    let apply = move |_| {
        let parts = untrack(|| chosen(&choices));
        spawn_local(async move {
            match ipc::invoke::<bool>("export_backup", json!({ "parts": parts })).await {
                Ok(true) => {
                    app.message.set(Some(tr("Копия сохранена").into()));
                    on_close.try_run(());
                }
                Ok(false) => {}
                Err(error) => app.message.set(Some(error)),
            }
        });
    };
    view! {
        <Modal title=tr("Экспорт настроек") on_close width=440>
            <p class="modal-text">{tr("Выберите, что сохранить в файл.")}</p>
            <div class="col gap6">{list(choices, [true; 6], notes)}</div>
            <div class="modal-foot">
                <button type="button" class="btn soft" on:click=move |_| on_close.run(())>{tr("Отмена")}</button>
                <button type="button" class="btn primary" disabled=move || none(&choices) on:click=apply>{tr("Экспортировать")}</button>
            </div>
        </Modal>
    }
}

#[component]
fn Import(info: Info, on_close: Callback<()>) -> impl IntoView {
    let app = App::expect();
    let choices = choices(info.parts);
    let parts = info.parts;
    let shown = [
        parts.settings,
        parts.hotkeys,
        parts.triggers,
        parts.overlays,
        parts.tickets,
        parts.rules,
    ];
    let apply = move |_| {
        let parts = untrack(|| chosen(&choices));
        spawn_local(async move {
            match ipc::invoke::<()>("import_backup", json!({ "parts": parts })).await {
                Ok(()) => app.message.set(Some(tr("Копия восстановлена").into())),
                Err(error) => app.message.set(Some(error)),
            }
            on_close.try_run(());
        });
    };
    view! {
        <Modal title=tr("Импорт настроек") on_close width=440>
            <div class="backup-file">
                <span class="ellipsis">{info.file.clone()}</span>
                <small>{trf!("{} КБ", info.size.div_ceil(1024))}</small>
            </div>
            <div class="col gap6">{list(choices, shown, Default::default())}</div>
            <small class="t-warning">{tr("Отмеченные разделы заменят то, что сейчас в приложении.")}</small>
            <div class="modal-foot">
                <button type="button" class="btn soft" on:click=move |_| on_close.run(())>{tr("Отмена")}</button>
                <button type="button" class="btn primary" disabled=move || none(&choices) on:click=apply>{tr("Импортировать")}</button>
            </div>
        </Modal>
    }
}
