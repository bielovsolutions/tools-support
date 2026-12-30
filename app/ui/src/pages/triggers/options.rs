// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

//! Switches, the base set, files and checks.

use super::Dialog;
use crate::components::{Dropdown, Icon, Segmented, Switch};
use crate::context::App;
use crate::{format, icons, ipc};
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::json;
use ts_core::i18n::{plural, tr, trf};
use ts_core::trigger::{ChangeKind, Duplicate, Gender, Priority};

#[component]
pub(super) fn Settings(dialog: RwSignal<Dialog>) -> impl IntoView {
    view! {
        <div class="split">
            <Options />
            <Update />
        </div>
        <div class="split">
            <Actions dialog />
            <Files />
        </div>
    }
}

#[component]
fn Options() -> impl IntoView {
    let app = App::expect();
    let settings = app.select(|s| s.settings.clone());
    let switch = move |label: &'static str,
                       hint: &'static str,
                       read: fn(&ts_core::settings::Settings) -> bool,
                       write: fn(&mut ts_core::settings::Settings, bool)| {
        view! {
            <div class="option">
                <span>{label}</span>
                <span class="option-hint">{hint}</span>
                <Switch
                    checked=Signal::derive(move || settings.with(read))
                    on_change=Callback::new(move |on| app.update_settings(|s| write(s, on)))
                    label=label
                />
            </div>
        }
    };
    let priority = Signal::derive(move || settings.with(|s| usize::from(s.priority == Priority::Custom)));
    let gender = Signal::derive(move || settings.with(|s| usize::from(s.gender == Gender::Female)));
    let instant_hint = tr("Срабатывает сразу после слова");
    view! {
        <section class="card options">
            <div class="card-label">{tr("Работа триггеров")}</div>
            {switch(tr("Базовые триггеры"), "", |s| s.base_triggers, |s, on| s.base_triggers = on)}
            {switch(tr("Кастомные триггеры"), "", |s| s.custom_triggers, |s, on| s.custom_triggers = on)}
            {switch(tr("Без пробела"), instant_hint, |s| s.instant_triggers, |s, on| s.instant_triggers = on)}
            <div class="option">
                <span class="grow">{tr("Приоритет")}</span>
                <div class="priority">
                    <Segmented
                        options=vec![tr("Базовые"), tr("Кастомные")]
                        selected=priority
                        on_pick=Callback::new(move |i| {
                            app.update_settings(|s| s.priority = if i == 0 { Priority::Base } else { Priority::Custom });
                        })
                    />
                </div>
            </div>
            <div class="option">
                <span class="grow">{tr("Род текста")}</span>
                <div class="gender">
                    <Dropdown
                        options=Signal::derive(|| vec![tr("Мужской род").to_owned(), tr("Женский род").to_owned()])
                        selected=gender
                        label=tr("Род текста")
                        on_pick=Callback::new(move |i| {
                            app.update_settings(|s| s.gender = if i == 0 { Gender::Male } else { Gender::Female });
                        })
                    />
                </div>
            </div>
        </section>
    }
}

/// Picks a new base file; shows a message when it was applied.
fn import_base(app: App) {
    spawn_local(async move {
        match ipc::invoke::<bool>("import_base", json!({})).await {
            Ok(true) => app.message.set(Some(tr("Базовые триггеры обновлены").into())),
            Ok(false) => {}
            Err(error) => app.message.set(Some(error)),
        }
    });
}

fn update_base(app: App) {
    spawn_local(async move {
        let text = match ipc::invoke::<()>("update_base", json!({})).await {
            Ok(()) => tr("Базовые триггеры обновлены").to_owned(),
            Err(error) => error,
        };
        app.message.set(Some(text));
    });
}

#[component]
fn Update() -> impl IntoView {
    let app = App::expect();
    let info = app.select(|s| s.triggers.clone());
    let date = move || {
        info.with(|t| {
            t.base_updated
                .map(|d| view! { <span class="date-chip">{trf!("от {}", format::day_month_short(d))}</span> })
        })
    };
    let counts = move || info.with(|t| (t.added, t.changed, t.removed));
    let summary = move || {
        if info.with(|t| t.base_updated.is_none()) {
            return view! { <span class="t-tertiary">{tr("Базовые триггеры ещё не загружены")}</span> }
                .into_any();
        }
        let part = |n: usize, class: &'static str, forms: &'static str| {
            (n > 0).then(|| {
                view! {
                    <span><b class=class>{n}</b>" " {plural(n as u64, forms)}</span>
                }
            })
        };
        let (added, changed, removed) = counts();
        if added + changed + removed == 0 {
            return view! { <span class="t-tertiary">{tr("Изменений не было")}</span> }.into_any();
        }
        view! {
            {part(added, "t-success", "добавлен|добавлено|добавлено")}
            {part(changed, "t-warning", "изменён|изменено|изменено")}
            {part(removed, "t-danger", "удалён|удалено|удалено")}
        }
        .into_any()
    };
    let server = app.select(|s| (s.server.address.is_some(), s.server.triggers));
    let update = move || {
        match server.get() {
        (false, _) => view! { <button type="button" class="btn primary wide" on:click=move |_| import_base(app)>{tr("Обновить")}</button> }.into_any(),
        (true, new) => view! {
            <button type="button" class="btn primary wide" disabled=!new on:click=move |_| update_base(app)>
                {if new { tr("Обновить с сервера") } else { tr("Нового на сервере нет") }}
            </button>
        }
        .into_any(),
    }
    };
    let rows = move || {
        info.with(|t| {
            t.changes
                .iter()
                .map(|change| {
                    let (class, text) = match change.kind {
                        ChangeKind::Added => ("t-success", tr("новый")),
                        ChangeKind::Changed => ("t-warning", tr("изменён")),
                        ChangeKind::Removed => ("t-danger", tr("удалён")),
                    };
                    view! {
                        <div class="change">
                            <b class="ellipsis">{change.word.clone()}</b>
                            <span class=class>{text}</span>
                        </div>
                    }
                })
                .collect_view()
        })
    };
    view! {
        <section class="card update">
            <div class="update-head">
                <span class="card-label">{tr("Обновление базовых триггеров")}</span>
                {date}
            </div>
            <div class="summary">{summary}</div>
            <div class="changes">{rows}</div>
            {update}
        </section>
    }
}

#[component]
fn Actions(dialog: RwSignal<Dialog>) -> impl IntoView {
    let app = App::expect();
    let open = move |folder: &'static str| app.run("open_folder", json!({ "folder": folder }));
    let reload = move |_| {
        spawn_local(async move {
            let text = match ipc::invoke::<()>("reload_triggers", json!({})).await {
                Ok(()) => tr("Триггеры перезагружены").to_owned(),
                Err(error) => error,
            };
            app.message.set(Some(text));
        });
    };
    let duplicates = move |_| {
        spawn_local(async move {
            match ipc::invoke::<Vec<Duplicate>>("find_duplicates", json!({})).await {
                Ok(found) if found.is_empty() => app.message.set(Some(tr("Дубликатов нет").into())),
                Ok(found) => dialog.set(Dialog::Duplicates(found)),
                Err(error) => app.message.set(Some(error)),
            }
        });
    };
    view! {
        <section class="card actions">
            <div class="card-label">{tr("Действия")}</div>
            <div class="action-group">
                <small>{tr("Файлы")}</small>
                <div>
                    <button type="button" class="btn" on:click=move |_| open("custom")>{tr("Открыть свои")}</button>
                    <button type="button" class="btn" on:click=move |_| open("base")>{tr("Открыть базовые")}</button>
                    <button type="button" class="btn" on:click=move |_| import_base(app)>{tr("Загрузить из файла")}</button>
                </div>
            </div>
            <div class="action-group">
                <small>{tr("Проверка · «Перезагрузить» читает файлы заново")}</small>
                <div>
                    <button type="button" class="btn" on:click=reload>{tr("Перезагрузить")}</button>
                    <button type="button" class="btn" on:click=duplicates>{tr("Проверить дубликаты")}</button>
                </div>
            </div>
        </section>
    }
}

#[component]
fn Files() -> impl IntoView {
    let app = App::expect();
    let dir = app.select(|s| s.data_dir.clone());
    let broken = app.select(|s| (s.triggers.broken_base.clone(), s.triggers.broken_custom.clone()));
    let row = move |title: &'static str, file: &'static str, folder: &'static str| {
        // Shown shortened; the copy button gives the full path.
        let full = move || format!("{}\\triggers\\{file}", dir.get());
        let short = move || {
            let full = full();
            match full.split_once('\\') {
                Some((drive, _)) if drive.ends_with(':') => {
                    format!("{drive}\\…\\ToolsSupport\\triggers\\{file}")
                }
                _ => full,
            }
        };
        let bad_lines = move || {
            broken.with(|(base, custom)| {
                let lines = if folder == "base" { base } else { custom };
                (!lines.is_empty()).then(|| {
                    let numbers = lines.iter().take(5).map(usize::to_string).collect::<Vec<_>>().join(", ");
                    view! { <small class="t-warning">{tr("Не разобраны строки: ")} {numbers} {(lines.len() > 5).then_some("…")}</small> }
                })
            })
        };
        view! {
            <div class="path">
                <span>{title}</span>
                <div class="path-box">
                    <button type="button" class="path-text ellipsis" title=full on:click=move |_| app.run("open_folder", json!({ "folder": "triggers" }))>
                        {short}
                    </button>
                    <button
                        type="button"
                        class="icon-btn"
                        aria-label=tr("Скопировать путь")
                        on:click=move |_| {
                            // The clipboard promise is not awaited: there is nothing to do with a refusal.
                            let _ = window().navigator().clipboard().write_text(&full());
                            app.message.set(Some(tr("Путь скопирован").into()));
                        }
                    >
                        <Icon svg=icons::COPY_14 />
                    </button>
                </div>
                {bad_lines}
            </div>
        }
    };
    view! {
        <section class="card files">
            <div class="files-head">
                <span class="card-label">{tr("Файлы")}</span>
                <small>{tr("клик открывает папку")}</small>
            </div>
            {row(tr("Базовые"), "base.txt", "base")}
            {row(tr("Кастомные"), "custom.txt", "custom")}
            <p>{tr("Свои триггеры не меняются при обновлении базовых")}</p>
        </section>
    }
}
