// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

use super::Row;
use crate::components::{Dropdown, Icon, PageHead, SectionHead};
use crate::context::App;
use crate::icons;
use leptos::prelude::*;
use ts_core::i18n::{Language, tr, trf};
use ts_core::settings::Page;
use ts_core::trigger::Contacts;

const PAGES: [(Page, &str); 6] = [
    (Page::Overlays, "Оверлеи"),
    (Page::Binds, "Бинды клавиш"),
    (Page::Triggers, "Триггеры"),
    (Page::Tickets, "Тикеты"),
    (Page::Faq, "FAQ"),
    (Page::Documentation, "Документация"),
];

#[component]
pub fn Personalization() -> impl IntoView {
    let app = App::expect();
    let language = app.select(|s| s.settings.language);
    view! {
        <PageHead title=tr("Персонализация") summary=Signal::stored(tr("Язык, разделы меню и подписи для ответов").to_owned()) />
        <SectionHead title=tr("Интерфейс") meta=tr("применяется сразу") />
        <Row title=tr("Язык приложения") text=Signal::stored(tr("Язык интерфейса биндера").to_owned())>
            <div class="language">
                <Dropdown
                    options=Signal::stored(Language::ALL.map(|l| l.name().to_owned()).to_vec())
                    selected=Signal::derive(move || Language::ALL.iter().position(|l| *l == language.get()).unwrap_or(0))
                    label=tr("Язык приложения")
                    on_pick=Callback::new(move |i: usize| app.update_settings(|s| s.language = Language::ALL[i]))
                />
            </div>
        </Row>
        <Row title=tr("Скрытие разделов в меню") text=Signal::stored(tr("Какие разделы показывать в боковой панели").to_owned())>
            <HiddenPages />
        </Row>
        <SectionHead title=tr("Контакты для триггеров") meta=tr("подставляются в ответы вместо переменных") />
        <ContactsCard />
    }
}

/// A list of checkboxes: which pages the sidebar shows.
#[component]
fn HiddenPages() -> impl IntoView {
    let app = App::expect();
    let hidden = app.select(|s| s.settings.hidden_pages.clone());
    let open = RwSignal::new(false);
    let label = move || match hidden.with(Vec::len) {
        0 => tr("Отображать все").to_owned(),
        n => trf!("Скрыто: {}", n),
    };
    let menu = move || {
        open.get().then(|| {
            let items = PAGES.map(|(page, name)| {
                let shown = move || !hidden.with(|h| h.contains(&page));
                view! {
                    <button
                        type="button"
                        role="checkbox"
                        aria-checked=move || shown().to_string()
                        on:click=move |_| app.update_settings(|s| {
                            if s.hidden_pages.contains(&page) {
                                s.hidden_pages.retain(|p| *p != page);
                            } else {
                                s.hidden_pages.push(page);
                            }
                        })
                    >
                        <span class="check"><Icon svg=icons::CHECK_10 /></span>
                        <span class="grow">{tr(name)}</span>
                    </button>
                }
            });
            view! {
                <div class="menu-backdrop" on:click=move |_| open.set(false)></div>
                <div class="menu checks">{items}</div>
            }
        })
    };
    view! {
        <div class="dropdown hidden-pages">
            <button type="button" class="select" aria-expanded=move || open.get().to_string() on:click=move |_| open.update(|o| *o = !*o)>
                <span>{label}</span>
                <Icon svg=icons::DOWN_12 />
            </button>
            {menu}
        </div>
    }
}

#[component]
fn ContactsCard() -> impl IntoView {
    let app = App::expect();
    let initial = app.state.with_untracked(|s| s.settings.contacts.clone());
    let field = move |label: &'static str,
                      variable: &'static str,
                      hint: &'static str,
                      value: String,
                      write: fn(&mut Contacts, String)| {
        view! {
            <label class="field grow">
                <span class="label contact-label"><b>{label}</b><i>{variable}</i></span>
                <input
                    class="input"
                    maxlength="64"
                    placeholder=hint
                    value=value
                    // Saved when the field is left or on Enter.
                    on:change=move |ev| {
                        let text = event_target_value(&ev).trim().to_owned();
                        app.update_settings(|s| write(&mut s.contacts, text));
                    }
                />
            </label>
        }
    };
    view! {
        <section class="card contacts">
            <div>
                {field(tr("Ваше имя"), "%name%", tr("Как вы представляетесь"), initial.name, |c, v| c.name = v)}
                {field(tr("Ваш контакт"), "%contact%", tr("Рабочая почта или ник"), initial.contact, |c, v| c.contact = v)}
                {field(tr("Контакт руководителя"), "%lead%", tr("Почта или ник руководителя"), initial.lead, |c, v| c.lead = v)}
            </div>
        </section>
    }
}
