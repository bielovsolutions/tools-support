// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

//! The signed-in person: profile, what the role allows, this computer and sign out.

use crate::components::{Icon, Modal, PageHead, SectionHead, Stat};
use crate::context::App;
use crate::pages::clock;
use crate::{format, icons};
use chrono::{DateTime, Utc};
use leptos::ev;
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::json;
use ts_core::api::{Account as Profile, Request};
use ts_core::i18n::{tr, trf};
use ts_core::team::{GROUPS, Role};
use ts_core::tickets::moscow;

/// Up to two first letters, for a round picture.
pub fn initials(name: &str) -> String {
    name.split([' ', '.', '_', '@'])
        .filter_map(|part| part.chars().next())
        .take(2)
        .flat_map(char::to_uppercase)
        .collect()
}

pub fn role_name(role: Role) -> &'static str {
    match role {
        Role::Agent => tr("Агент поддержки"),
        Role::Senior => tr("Старший смены"),
        Role::Lead => tr("Руководитель"),
    }
}

pub fn group_name(group: usize) -> &'static str {
    tr(GROUPS.get(group).copied().unwrap_or(GROUPS[0]))
}

fn rights(role: Role) -> &'static [&'static str] {
    match role {
        Role::Lead => &[
            "Создавать токены для любой роли, в том числе руководителя",
            "Менять роли и смены, заменять токены",
            "Убирать участников: их токен сразу отключается",
            "Видеть тикеты всей команды",
        ],
        Role::Senior => &[
            "Создавать токены агентам своей смены",
            "Изменять и убирать агентов своей смены",
            "Видеть их тикеты",
        ],
        Role::Agent => &["Видеть свою смену и руководителя", "Менять своё имя"],
    }
}

fn moment(at: DateTime<Utc>) -> String {
    let at = moscow(at);
    trf!(
        "{}, {} МСК",
        format::day_month(at.date_naive()),
        at.format("%H:%M")
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Dialog {
    None,
    Rename,
    SignOut,
}

#[component]
pub fn Account() -> impl IntoView {
    let app = App::expect();
    let profile = app.account();
    let version = app.select(|s| s.version.clone());
    let server = app.select(|s| s.server.clone());
    let here = move || server.with(|s| s.address.is_none() || s.online);
    let today = clock().today;
    let day = Memo::new(move |_| app.state.with(|s| s.ledger.day(today.get())));
    let week = move || {
        app.state.with(|s| {
            let days = s.ledger.week(today.get());
            format::number(days.iter().map(|(_, d)| u64::from(d.count)).sum::<u64>())
        })
    };
    let dialog = RwSignal::new(Dialog::None);
    let close = Callback::new(move |()| dialog.set(Dialog::None));
    let modal = move || match dialog.get() {
        Dialog::None => ().into_any(),
        Dialog::Rename => view! { <Rename name=profile.get_untracked().name close /> }.into_any(),
        Dialog::SignOut => view! { <SignOut close /> }.into_any(),
    };
    let facts = move || {
        let p: Profile = profile.get();
        let manager = p
            .manager
            .unwrap_or_else(|| tr("Никому, вы руководите командой").to_owned());
        let joined = p.joined.map_or_else(String::new, format::day_month);
        [
            (tr("Роль"), role_name(p.role).to_owned()),
            (tr("Смена"), if p.role == Role::Lead { tr("Все смены").to_owned() } else { group_name(p.group).to_owned() }),
            (tr("Подчиняетесь"), manager),
            (tr("В команде с"), joined),
        ]
        .map(|(label, value)| view! { <div class="fact"><span>{label}</span><b class="ellipsis">{value}</b></div> })
    };
    let allowed = move || {
        rights(profile.with(|p| p.role))
            .iter()
            .map(|text| view! { <li><Icon svg=icons::CHECK_10 />{tr(text)}</li> })
            .collect_view()
    };
    let history = move || {
        profile
            .with(|p| p.sign_ins.clone())
            .into_iter()
            .enumerate()
            .map(|(i, at)| {
                view! {
                    <div class="fact">
                        <span>{if i == 0 { tr("Текущий вход") } else { tr("Вход#прошлый") }}</span>
                        <b>{moment(at)}</b>
                    </div>
                }
            })
            .collect_view()
    };
    view! {
        <PageHead
            title=tr("Аккаунт")
            summary=Signal::derive(move || profile.with(|p| format!("{} · {}", p.name, role_name(p.role))))
        />
        <SectionHead title=tr("Профиль") meta=Signal::derive(move || if server.with(|s| s.address.is_some()) { tr("данные команды на сервере") } else { tr("без сервера, данные на этом компьютере") }.to_owned()) />
        <div class="overview pair">
            <section class="card hero">
                <div class="hero-head">
                    <span>{tr("Вы вошли как")}</span>
                    <span class="hero-pill" class:off=move || !here()><i class="dot"></i>{move || if here() { tr("в сети") } else { tr("нет связи с сервером") }}</span>
                </div>
                <div class="profile">
                    <span class="avatar big">{move || profile.with(|p| initials(&p.name))}</span>
                    <div class="two-lines">
                        <b class="ellipsis">{move || profile.with(|p| p.name.clone())}</b>
                        <small class="ellipsis">{move || profile.with(|p| role_name(p.role))}</small>
                    </div>
                </div>
                <button type="button" class="btn ink" on:click=move |_| dialog.set(Dialog::Rename)>{tr("Изменить имя")}</button>
            </section>
            <div class="stat-col">
                <Stat label=tr("Тикеты сегодня") value=Signal::derive(move || format::number(day.with(|d| d.count))) note=Signal::derive(move || trf!("из {}", format::number(day.with(|d| d.norm)))) />
                <Stat label=tr("За неделю") value=Signal::derive(week) note=Signal::stored(tr("тикетов").to_owned()) />
            </div>
        </div>
        <SectionHead title=tr("Роль и права") meta=Signal::stored(tr("права назначает тот, кто выше по роли").to_owned()) />
        <div class="columns">
            <section class="card facts">{facts}</section>
            <section class="card facts">
                <span class="card-label">{tr("Вам доступно")}</span>
                <ul class="points">{allowed}</ul>
            </section>
        </div>
        <SectionHead title=tr("Это устройство") meta=Signal::stored(tr("здесь вы вошли").to_owned()) />
        <section class="card facts">
            <div class="device">
                <span class="device-icon"><Icon svg=icons::MONITOR_15 /></span>
                <div class="two grow">
                    <b class="ellipsis">{move || profile.with(|p| p.device.clone())}</b>
                    <small>{move || format!("Windows · Tools Support {}", version.get())}</small>
                </div>
                <span class="status"><i class="dot success"></i>{tr("Активно")}</span>
            </div>
            {history}
        </section>
        <SectionHead title=tr("Сеанс") meta=Signal::stored(String::new()) />
        <section class="card setting">
            <div class="grow">
                <h2>{tr("Обучение")}</h2>
                <p>{tr("Три экрана о программе и короткий тур по меню")}</p>
            </div>
            <button type="button" class="btn slim" on:click=move |_| app.update_settings(|s| s.guide = 0)>{tr("Пройти ещё раз")}</button>
        </section>
        <section class="card setting">
            <div class="grow">
                <h2>{tr("Выход из аккаунта")}</h2>
                <p>{tr("Триггеры, тикеты и настройки останутся на компьютере")}</p>
            </div>
            <button type="button" class="btn slim text-danger" on:click=move |_| dialog.set(Dialog::SignOut)>{tr("Выйти")}</button>
        </section>
        {modal}
    }
}

#[component]
fn Rename(name: String, close: Callback<()>) -> impl IntoView {
    let name = RwSignal::new(name);
    let error = RwSignal::new(String::new());
    let submit = move |event: ev::SubmitEvent| {
        event.prevent_default();
        let name = name.get_untracked();
        spawn_local(async move {
            let request = Request::Rename { name };
            match crate::ipc::invoke::<Option<String>>("team", json!({ "request": request })).await {
                Ok(_) => {
                    close.try_run(());
                }
                Err(text) => {
                    error.try_set(text);
                }
            }
        });
    };
    view! {
        <Modal title=tr("Ваше имя") on_close=close width=420>
            <form class="member-form" on:submit=submit>
                <label class="field">
                    <span class="label">{tr("Имя и фамилия")}</span>
                    <input class="input" maxlength="40" prop:value=move || name.get() on:input=move |ev| name.set(event_target_value(&ev)) />
                </label>
                <p class="form-error" role="alert">{move || error.get()}</p>
                <div class="modal-foot">
                    <button type="button" class="btn ghost" on:click=move |_| close.run(())>{tr("Отмена")}</button>
                    <button type="submit" class="btn primary">{tr("Сохранить")}</button>
                </div>
            </form>
        </Modal>
    }
}

#[component]
fn SignOut(close: Callback<()>) -> impl IntoView {
    let app = App::expect();
    view! {
        <Modal title=tr("Выйти из аккаунта?") on_close=close width=420>
            <p class="modal-text">{tr("Чтобы войти снова, понадобится токен. Если он не сохранён, попросите новый у руководителя.")}</p>
            <div class="modal-foot">
                <button type="button" class="btn soft" on:click=move |_| close.run(())>{tr("Остаться")}</button>
                <button type="button" class="btn danger" on:click=move |_| app.run("sign_out", json!({}))>{tr("Выйти")}</button>
            </div>
        </Modal>
    }
}
