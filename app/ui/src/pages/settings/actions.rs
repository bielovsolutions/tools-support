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
use std::time::Duration;
use ts_core::backup::Parts;
use ts_core::i18n::{tr, trf};

#[component]
pub fn Actions() -> impl IntoView {
    let app = App::expect();
    let dir = app.select(|s| s.data_dir.clone());
    let elevated = app.select(|s| s.elevated);
    let reset = RwSignal::new(false);
    let close = Callback::new(move |()| reset.set(false));
    let size = RwSignal::new(0u64);
    let measure = move || {
        spawn_local(async move {
            if let Ok(bytes) = ipc::invoke::<u64>("cache_size", json!({})).await {
                size.try_set(bytes);
            }
        });
    };
    measure();
    let clear = move |_| {
        spawn_local(async move {
            let text = match ipc::invoke::<()>("clear_cache", json!({})).await {
                Ok(()) => tr("Кэш очищен").to_owned(),
                Err(error) => error,
            };
            app.message.set(Some(text));
            // The browser engine deletes the files a little after it answers.
            set_timeout(measure, Duration::from_secs(1));
        });
    };
    let cache = Signal::derive(move || {
        let text = tr("Временные файлы окна. Триггеры, тикеты и настройки остаются");
        // Nothing to say while it is being measured or when there is no folder.
        match size.get() {
            0 => text.to_owned(),
            bytes => trf!("Сейчас около {}. {}", format::size(bytes), text),
        }
    });
    let rights = Signal::derive(move || {
        if elevated.get() {
            tr("Приложение запущено от администратора").to_owned()
        } else {
            tr("Обычные права. В программах, запущенных от администратора, замены и клавиши не сработают")
                .to_owned()
        }
    });
    view! {
        <PageHead title=tr("Действия") summary=Signal::stored(tr("Папка биндера, права доступа и сброс").to_owned()) />
        <SectionHead title=tr("Приложение") meta=tr("где лежат файлы и с какими правами запущено") />
        <section class="card setting folder">
            <div class="grow">
                <h2>{tr("Папка биндера")}</h2>
                <span class="path-chip selectable">{move || dir.get()}</span>
            </div>
            <button type="button" class="btn slim" on:click=move |_| app.run("open_folder", json!({ "folder": "data" }))>{tr("Открыть папку")}</button>
        </section>
        <Row title=tr("Права доступа") text=rights>
            <Show when=move || !elevated.get()>
                <button type="button" class="btn slim" on:click=move |_| app.run("restart_elevated", json!({}))>{tr("Перезапустить от администратора")}</button>
            </Show>
        </Row>
        <SectionHead title=tr("Данные") meta=tr("кэш и настройки по умолчанию") />
        <Row title=tr("Очистить кэш приложения") text=cache>
            <button type="button" class="btn slim" on:click=clear>{tr("Очистить кэш")}</button>
        </Row>
        <Row title=tr("Сбросить все настройки") text=Signal::stored(tr("Вернёт настройки по умолчанию. Перед сбросом приложение предложит сделать копию").to_owned())>
            <button type="button" class="btn slim text-danger" on:click=move |_| reset.set(true)>{tr("Сбросить")}</button>
        </Row>
        {move || reset.get().then(|| view! { <Reset on_close=close /> })}
    }
}

#[component]
fn Reset(on_close: Callback<()>) -> impl IntoView {
    let app = App::expect();
    let copy_first = RwSignal::new(true);
    let apply = move |_| {
        spawn_local(async move {
            if copy_first.get_untracked() {
                match ipc::invoke::<bool>("export_backup", json!({ "parts": Parts::ALL })).await {
                    Ok(true) => {}
                    // Cancelling the file dialog cancels the reset too.
                    Ok(false) => return,
                    Err(error) => {
                        app.message.set(Some(error));
                        return;
                    }
                }
            }
            app.run("reset_settings", json!({}));
            on_close.try_run(());
        });
    };
    view! {
        <Modal title=tr("Сбросить все настройки?") on_close width=440>
            <p class="modal-text">{tr("Настройки, бинды и счётчик вернутся к значениям по умолчанию. Свои триггеры, оверлеи и тикеты останутся.")}</p>
            <button type="button" class="check-row" role="checkbox" aria-checked=move || copy_first.get().to_string() on:click=move |_| copy_first.update(|c| *c = !*c)>
                <span class="check"><Icon svg=icons::CHECK_10 /></span>
                {tr("Сначала сохранить копию")}
            </button>
            <div class="modal-foot">
                <button type="button" class="btn soft" on:click=move |_| on_close.run(())>{tr("Отмена")}</button>
                <button type="button" class="btn danger" on:click=apply>{tr("Сбросить")}</button>
            </div>
        </Modal>
    }
}
