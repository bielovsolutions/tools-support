// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

//! The pictures of the first run screens, built from the app's own elements.

use crate::components::{Icon, Logo};
use crate::icons;
use leptos::prelude::*;
use ts_core::i18n::tr;

#[component]
fn Panel(children: Children) -> impl IntoView {
    view! {
        <aside class="promo" data-tauri-drag-region>
            <div class="promo-brand">
                <Logo />
                "Tools Support"
            </div>
            <div class="promo-art" aria-hidden="true">{children()}</div>
        </aside>
    }
}

/// Next to the sign-in form: the counter, the thing seen most.
#[component]
pub fn Welcome() -> impl IntoView {
    view! { <Norm /> }
}

/// The small white card that overlaps a picture.
#[component]
fn Float(
    icon: &'static str,
    title: &'static str,
    text: &'static str,
    #[prop(optional)] class: &'static str,
) -> impl IntoView {
    view! {
        <div class=format!("float {class}")>
            <span><Icon svg=icon /></span>
            <div><b>{title}</b><small>{text}</small></div>
        </div>
    }
}

#[component]
pub fn Norm() -> impl IntoView {
    let week = [
        (tr("Пн"), 86),
        (tr("Вт"), 74),
        (tr("Ср"), 96),
        (tr("Чт"), 50),
        (tr("Пт"), 0),
        (tr("Сб"), 0),
        (tr("Вс"), 0),
    ]
    .map(|(day, height)| {
        view! {
            <div class:now={day == tr("Чт")}>
                <span><i style:height=format!("{height}%")></i></span>
                <small>{day}</small>
            </div>
        }
    });
    view! {
        <Panel>
            <div class="demo demo-norm">
                <div class="demo-head"><span class="demo-icon"><Icon svg=icons::INBOX_15 /></span><b>{tr("Сегодня")}</b><small>{tr("чт, 21:30 МСК")}</small></div>
                <div class="demo-big"><b>"64"</b>{tr("из 100")}</div>
                <div class="demo-bar"><i style="width:64%"></i></div>
                <div class="demo-week">{week}</div>
            </div>
            <Float class="right" icon=icons::ADD_15 title=tr("+1 тикет") text=tr("Клавиша F6, не переключая окно") />
        </Panel>
    }
}

#[component]
pub fn Triggers() -> impl IntoView {
    let rows = [
        (tr("спс"), tr("Спасибо за обращение, хорошего дня!")),
        (tr("жду"), tr("Жду от вас ответа, заявка открыта.")),
        (tr("передал"), tr("Передал вопрос коллегам, вернусь с ответом.")),
    ]
    .map(|(word, text)| view! { <div class="demo-row"><b>{word}</b><span>{text}</span></div> });
    view! {
        <Panel>
            <div class="typed"><b>{tr("привет")}</b><i></i><small>{tr("пробел")}</small></div>
            <div class="demo demo-triggers">
                <div class="demo-head"><span class="demo-icon"><Icon svg=icons::BOLT_15 /></span><b>{tr("Готовый ответ")}</b><small>{tr("сразу")}</small></div>
                <div class="bubble">{tr("Здравствуйте! Меня зовут Анна, сейчас помогу с вашим вопросом.")}</div>
                {rows}
            </div>
            <Float class="right" icon=icons::LAYERS_15 title=tr("Свои и базовые") text=tr("свои добавляются рядом") />
        </Panel>
    }
}

#[component]
pub fn Menu() -> impl IntoView {
    let tabs = [
        (icons::INBOX_14, tr("Тикеты")),
        (icons::BOLT_15, tr("Триггеры")),
        (icons::QUESTION_14, tr("Правила")),
        (icons::MONITOR_14, tr("Оверлеи")),
    ]
    .map(|(icon, name)| view! { <span><Icon svg=icon />{name}</span> });
    view! {
        <Panel>
            <div class="keys"><b>"Alt"</b><i>"+"</i><b>"Z"</b></div>
            <div class="demo-tabs">{tabs}</div>
            <div class="demo demo-counter">
                <div class="demo-head"><b>{tr("Тикеты")}</b><small>{tr("осталось 36")}</small></div>
                <div class="demo-big"><b>"64"</b>"/ 100"</div>
                <div class="demo-bar"><i style="width:64%"></i></div>
            </div>
        </Panel>
    }
}
