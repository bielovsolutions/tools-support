// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

//! First start: three screens about what the app does, then a short tour that
//! shows where those things are.

mod art;
mod tour;

pub use art::Welcome;
pub use tour::Tour;
use ts_core::i18n::{tr, trf};

use crate::components::Icon;
use crate::context::{App, Route};
use crate::motion::{self, Part};
use crate::{format, icons, ipc};
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::json;
use ts_core::keys;
use ts_core::settings::GUIDE_VERSION;

const STEPS: usize = 3;

#[component]
pub fn Onboarding() -> impl IntoView {
    let app = App::expect();
    let step = RwSignal::new(0usize);
    // 1 when the next step comes from the right, -1 on the way back.
    let from = RwSignal::new(1);
    let go = move |to: usize| {
        let side = if to < step.get_untracked() { -1 } else { 1 };
        // Runs a frame later, when «Skip» may have closed these screens: only sets.
        motion::swap(Part::Step, move || {
            from.set(side);
            step.set(to);
        });
    };
    let finish = move |tour: bool| {
        app.route.set(Route::Home);
        app.guide.set(tour.then_some(0));
        app.update_settings(|s| s.guide = GUIDE_VERSION);
    };
    let body = move || {
        // The keys as they are set now, not as they were out of the box.
        let keys = app.state.with_untracked(|s| s.settings.hotkeys.clone());
        let (title, text, points) = match step.get() {
            0 => (
                tr("Короткое слово вместо длинного ответа").to_owned(),
                tr("Наберите слово в любом поле и нажмите пробел. Программа заменит его готовым ответом.")
                    .to_owned(),
                [
                    tr("Работает в браузере, мессенджере и других программах"),
                    tr("Свои слова добавляются в разделе «Триггеры»"),
                ],
            ),
            1 => (
                tr("Тикеты считаются одной клавишей").to_owned(),
                match (keys.ticket_add, keys.ticket_remove) {
                    (Some(add), Some(remove)) => trf!(
                        "{} прибавляет тикет, {} убирает. Окно переключать не нужно.",
                        keys::label(add),
                        keys::label(remove)
                    ),
                    _ => {
                        tr("Назначьте клавиши, и тикет будет прибавляться без переключения окна.").to_owned()
                    }
                },
                [
                    tr("Норма на день и счёт за неделю на вкладке «Тикеты»"),
                    tr("Новый день начинается в 00:00 по Москве"),
                ],
            ),
            _ => (
                match keys.menu_key {
                    Some(menu) => trf!("Быстрое меню по {}", keys::label(menu)),
                    None => tr("Быстрое меню").to_owned(),
                },
                tr("Открывается поверх окна, в котором вы работаете.").to_owned(),
                [
                    tr("Тикеты, триггеры, правила и оверлеи в одном месте"),
                    tr("Счётчик можно оставить на экране постоянно"),
                ],
            ),
        };
        let points = points.map(|text| view! { <li><Icon svg=icons::CHECK_10 />{text}</li> });
        view! {
            <div class="first-body">
                <h1>{title}</h1>
                <p>{text}</p>
                <ul class="points">{points}</ul>
                {(step.get_untracked() == 0).then(|| view! { <BaseTriggers /> })}
            </div>
        }
    };
    let art = move || match step.get() {
        0 => view! { <art::Triggers /> }.into_any(),
        1 => view! { <art::Norm /> }.into_any(),
        _ => view! { <art::Menu /> }.into_any(),
    };
    let dots = (0..STEPS)
        .map(|i| view! { <i class:on=move || i == step.get()></i> })
        .collect_view();
    view! {
        <div class="onboarding" style:--from=move || from.get().to_string() data-tauri-drag-region>
            {art}
            <div class="first-form steps-form">
                <div class="first-head">
                    <span>{move || trf!("Шаг {} из {}", step.get() + 1, STEPS)}</span>
                    <span class="steps" aria-hidden="true">{dots}</span>
                </div>
                {body}
                <div class="first-foot">
                    <button type="button" class="btn ghost left" on:click=move |_| finish(false)>{tr("Пропустить")}</button>
                    <Show when=move || step.get() != 0>
                        <button type="button" class="btn soft" on:click=move |_| go(step.get_untracked().saturating_sub(1))>{tr("Назад")}</button>
                    </Show>
                    <button type="button" class="btn primary" on:click=move |_| {
                        let next = step.get_untracked() + 1;
                        if next < STEPS {
                            go(next);
                        } else {
                            finish(true);
                        }
                    }>{move || if step.get() + 1 < STEPS { tr("Далее") } else { tr("Начать работу") }}</button>
                </div>
            </div>
        </div>
    }
}

/// The base set of triggers, offered where triggers are first explained.
#[component]
fn BaseTriggers() -> impl IntoView {
    let app = App::expect();
    let base = app.select(|s| s.triggers.base);
    let import = move |_| {
        spawn_local(async move {
            if let Err(error) = ipc::invoke::<bool>("import_base", json!({})).await {
                app.message.set(Some(error));
            }
        });
    };
    view! {
        <div class="base-set">
            <div class="grow">
                <b>{tr("Базовый набор")}</b>
                <small>{move || match base.get() {
                    0 => tr("Файл с готовыми ответами. Можно загрузить позже.").to_owned(),
                    n => trf!("Загружено: {}", format::number(n as u64)),
                }}</small>
            </div>
            <button type="button" class="btn slim" on:click=import>
                {move || if base.get() == 0 { tr("Выбрать файл") } else { tr("Заменить") }}
            </button>
        </div>
    }
}
