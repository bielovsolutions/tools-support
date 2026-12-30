// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

use super::today::{Month, TodayCard, WeekCard, month};
use crate::components::{AreaChart, Icon, Modal};
use crate::context::App;
use crate::{format, icons};
use leptos::prelude::*;
use serde_json::json;
use ts_core::i18n::{tr, trf};

#[component]
pub fn Home() -> impl IntoView {
    view! {
        <div class="split">
            <TodayCard />
            <WeekCard />
        </div>
        <div class="home-body">
            <MonthCard />
            <div class="home-side">
                <TriggersCard />
                <VersionCard />
            </div>
        </div>
    }
}

#[component]
fn MonthCard() -> impl IntoView {
    let Month { days, total, change } = month();
    let delta = move || {
        change.get().map(|value| {
            let down = value < 0.0;
            view! {
                <span class="delta" class:down=down>
                    <Icon svg=icons::UP_12 />
                    {format::percent(value)}
                </span>
            }
        })
    };
    let empty = move || {
        (total.get() == 0).then(|| view! {
        <p class="chart-empty">{tr("Пока нет тикетов. Нажмите +1 или клавишу бинда, и здесь появится график.")}</p>
    })
    };
    view! {
        <section class="card month">
            <div class="month-head">
                <div class="card-label">{tr("Тикеты за 30 дней")}</div>
                <div class="month-value"><b>{move || format::number(total.get())}</b>{delta}</div>
            </div>
            <AreaChart days />
            {empty}
        </section>
    }
}

#[component]
fn TriggersCard() -> impl IntoView {
    let app = App::expect();
    let info = app.select(|s| s.triggers.clone());
    let total = move || info.with(|t| format::number((t.base + t.custom) as u64));
    let added = move || {
        let n = info.with(|t| t.added);
        (n > 0).then(|| view! { <span class="added">"+" {n}</span> })
    };
    // Widths of the two parts of the 200 px bar with a 4 px gap between them.
    let share = move |base: bool| {
        info.with(|t| {
            let all = t.base + t.custom;
            if all == 0 {
                return 0.0;
            }
            let part = if base { t.base } else { t.custom };
            196.0 * part as f64 / all as f64
        })
    };
    view! {
        <section class="card triggers-card">
            <div class="card-label">{tr("Триггеры")}</div>
            <div class="big-value"><b>{total}</b>{added}</div>
            <div class="share">
                <i class="base" style:width=move || format!("{}px", share(true))></i>
                <i class="custom" style:width=move || format!("{}px", share(false))></i>
            </div>
            <div class="legend">
                <div><i class="dot base"></i><span class="grow">{tr("Базовые")}</span><b>{move || info.with(|t| format::number(t.base as u64))}</b></div>
                <div><i class="dot custom"></i><span class="grow">{tr("Свои")}</span><b>{move || info.with(|t| format::number(t.custom as u64))}</b></div>
            </div>
        </section>
    }
}

#[component]
fn VersionCard() -> impl IntoView {
    let app = App::expect();
    let version = app.select(|s| s.version.clone());
    let news = RwSignal::new(false);
    let server = app.select(|s| s.server.clone());
    let status = move || {
        server.with(|s| match (&s.address, &s.release) {
            (None, _) => tr("Без сервера обновления не проверяются").to_owned(),
            (_, Some(version)) => trf!("Доступна версия {}", version),
            (_, None) if s.online => tr("Новых версий нет").to_owned(),
            (_, None) => tr("Нет связи с сервером").to_owned(),
        })
    };
    let download = move || {
        server.with(|s| s.release.is_some()).then(|| view! {
            <button type="button" class="btn primary wide" on:click=move |_| app.run("download_app", json!({}))>{tr("Скачать")}</button>
        })
    };
    let close = Callback::new(move |()| news.set(false));
    let dialog = move || {
        news.get().then(|| {
            view! {
                <Modal title=tr("Что нового") on_close=close width=520>
                    <div class="release">
                        <div class="release-head"><b>{version}</b></div>
                        <p>{tr("Первый релиз биндера")}</p>
                        <p>{tr("Счётчик тикетов и норма на день")}</p>
                        <p>{tr("Базовые и свои триггеры во всех программах Windows")}</p>
                        <p>{tr("Оверлеи и быстрое меню по Alt + Z поверх любой программы")}</p>
                    </div>
                </Modal>
            }
        })
    };
    view! {
        <section class="card version-card">
            <div>
                <div class="card-label">{tr("Версия")}</div>
                <div class="big-value"><b>{version}</b></div>
                <div class="status-line">{status}</div>
            </div>
            <div class="version-actions">
                {download}
                <button type="button" class="btn wide" on:click=move |_| news.set(true)>{tr("Что нового?")}</button>
            </div>
        </section>
        {dialog}
    }
}
