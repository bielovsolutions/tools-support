// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

//! The way in: a token given out by a lead or a senior. The very first lead gets
//! theirs from a console (`lead.rs` of the backend).

use super::onboarding::Welcome;
use crate::context::App;
use crate::ipc;
use leptos::ev;
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::json;
use ts_core::i18n::{self, Language, tr, trf};

#[component]
pub fn Login() -> impl IntoView {
    let app = App::expect();
    // Offered in the other language: the settings are out of reach before signing in.
    let other = match i18n::current() {
        Language::Russian => Language::English,
        Language::English => Language::Russian,
    };
    let (first, server) = app
        .state
        .with_untracked(|s| (s.needs_lead, s.server.address.clone()));
    let token = RwSignal::new(String::new());
    let error = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let submit = move |event: ev::SubmitEvent| {
        event.prevent_default();
        let typed = token.get_untracked();
        if busy.get_untracked() {
            return;
        }
        if typed.trim().is_empty() {
            error.set(tr("Вставьте токен").to_owned());
            return;
        }
        busy.set(true);
        spawn_local(async move {
            // The backend answers with a new state, which swaps the screen.
            if let Err(text) = ipc::invoke::<()>("sign_in", json!({ "token": typed })).await {
                error.try_set(text);
            }
            busy.try_set(false);
        });
    };
    let hint = match server {
        Some(address) => trf!("Токен выдаёт руководитель или старший смены. Сервер: {}", address.trim_start_matches("https://")),
        None if first => tr("В команде ещё никого нет. Если вы руководитель, откройте файл «lead.cmd» в папке приложения: он задаст пару вопросов и выдаст токен.").to_owned(),
        None => tr("Токен выдаёт руководитель или старший смены. Сервер не подключён, команда живёт на этом компьютере.").to_owned(),
    };
    view! {
        <div class="onboarding" data-tauri-drag-region>
            <Welcome />
            <form class="first-form" on:submit=submit>
                <h1>{tr("Вход")}</h1>
                <p>{tr("Войдите по своему токену.")}</p>
                <label class="field">
                    <span class="label">{tr("Токен")}</span>
                    <input
                        class="input token"
                        autofocus=true
                        autocomplete="off"
                        spellcheck="false"
                        maxlength="60"
                        placeholder="xxxxxxxx-xxxx-4xxx-xxxx-xxxxxxxxxxxx"
                        prop:value=move || token.get()
                        on:input=move |ev| { error.set(String::new()); token.set(event_target_value(&ev)) }
                    />
                </label>
                <p class="form-error" role="alert">{move || error.get()}</p>
                <button type="submit" class="btn primary wide" disabled=move || busy.get()>{move || if busy.get() { tr("Проверяем…") } else { tr("Войти") }}</button>
                <button type="button" class="link" on:click=move |_| app.update_settings(|s| s.language = other)>{other.name()}</button>
                <p class="note-line">{hint}</p>
            </form>
        </div>
    }
}
