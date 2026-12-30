// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

mod counter;
mod custom;
mod preview;
mod store;

use crate::components::{Dropdown, Icon, Modal, PageHead, SectionHead, Switch};
use crate::context::App;
use crate::{format, icons};
use leptos::prelude::*;
use ts_core::i18n::{tr, trf};
use ts_core::overlay::{Anchor, Content, Position};

/// What the right side of the page edits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Selection {
    Counter,
    Custom(u32),
    /// A new overlay that is not created yet.
    Draft,
}

const ANCHOR_NAMES: [&str; 6] = [
    "Слева сверху",
    "Сверху по центру",
    "Справа сверху",
    "Слева снизу",
    "Снизу по центру",
    "Справа снизу",
];

fn position_name(position: Position) -> &'static str {
    match position {
        Position::Anchor(anchor) => {
            tr(ANCHOR_NAMES[Anchor::ALL.iter().position(|a| *a == anchor).unwrap_or(0)])
        }
        Position::At { .. } => tr("Своё место"),
    }
}

/// Corner choice; a dragged overlay shows «Своё место».
#[component]
fn PositionField(#[prop(into)] position: Signal<Position>, on_pick: Callback<Position>) -> impl IntoView {
    let options = Signal::derive(move || {
        let mut names: Vec<String> = ANCHOR_NAMES.map(|name| tr(name).to_owned()).to_vec();
        if matches!(position.get(), Position::At { .. }) {
            names.push(tr("Своё место").to_owned());
        }
        names
    });
    let selected = Signal::derive(move || match position.get() {
        Position::Anchor(anchor) => Anchor::ALL.iter().position(|a| *a == anchor).unwrap_or(0),
        Position::At { .. } => Anchor::ALL.len(),
    });
    let pick = Callback::new(move |index: usize| {
        if let Some(anchor) = Anchor::ALL.get(index) {
            on_pick.run(Position::Anchor(*anchor));
        }
    });
    view! {
        <div class="field">
            <span class="label">{tr("Положение")}</span>
            <Dropdown options selected on_pick=pick label=tr("Положение") />
        </div>
    }
}

#[component]
fn Slider(
    #[prop(into)] label: &'static str,
    #[prop(into)] value: Signal<u8>,
    on_change: Callback<u8>,
) -> impl IntoView {
    let min = ts_core::overlay::MIN_OPACITY;
    // The thumb follows the mouse by itself: the saved value comes back a moment
    // later and would pull it back.
    let live = RwSignal::new(value.get_untracked());
    // Saving writes a file and moves the windows, so a drag is passed on a few
    // times a second and not at every step of the mouse.
    let waiting = StoredValue::new(false);
    let pass_on = move || {
        if waiting.get_value() {
            return;
        }
        waiting.set_value(true);
        set_timeout(
            move || {
                waiting.try_set_value(false);
                if let Some(number) = live.try_get_untracked() {
                    on_change.try_run(number);
                }
            },
            std::time::Duration::from_millis(80),
        );
    };
    let fill = move || {
        format!(
            "{:.1}%",
            f64::from(live.get().saturating_sub(min)) * 100.0 / f64::from(100 - min)
        )
    };
    view! {
        <label class="field">
            <span class="label slider-label">{label}<b>{move || format!("{}%", live.get())}</b></span>
            <input
                type="range"
                class="slider"
                min=min.to_string()
                max="100"
                step="1"
                style:--fill=fill
                prop:value=move || live.get().to_string()
                on:input=move |ev| {
                    if let Ok(number) = event_target_value(&ev).parse() {
                        live.set(number);
                        pass_on();
                    }
                }
            />
        </label>
    }
}

#[component]
pub fn Overlays() -> impl IntoView {
    let app = App::expect();
    let selection = RwSignal::new(Selection::Counter);
    let right = move || match selection.get() {
        Selection::Counter => view! { <counter::CounterSettings /> }.into_any(),
        Selection::Custom(id) => view! { <custom::CustomSettings id /> }.into_any(),
        Selection::Draft => view! { <custom::Draft selection /> }.into_any(),
    };
    // A deleted or replaced overlay hands the selection back to the counter.
    Effect::new(move || {
        if let Selection::Custom(id) = selection.get()
            && app.state.with(|s| s.overlays.iter().all(|o| o.id != id))
        {
            selection.set(Selection::Counter);
        }
    });
    let summary = Signal::derive(move || {
        app.state.with(|s| {
            let on =
                usize::from(s.settings.counter.enabled) + s.overlays.iter().filter(|o| o.enabled).count();
            trf!("{} на экране · своих {}", on, s.overlays.len())
        })
    });
    let editing = Signal::derive(move || match selection.get() {
        Selection::Counter => tr("Счётчик тикетов").to_owned(),
        Selection::Custom(id) => app.state.with(|s| {
            s.overlays
                .iter()
                .find(|o| o.id == id)
                .map_or_else(String::new, |o| o.name.clone())
        }),
        Selection::Draft => tr("Новый оверлей").to_owned(),
    });
    view! {
        <PageHead title=tr("Оверлеи") summary />
        <div class="toolbar-row">
            <preview::Actions selection />
            <div class="grow"></div>
            <button type="button" class="btn primary" on:click=move |_| selection.set(Selection::Draft)>
                <span class="plus">"+"</span>{tr("Новый оверлей")}
            </button>
        </div>
        <SectionHead title=tr("Предпросмотр") meta=tr("блоки стоят там же, где на экране") />
        <preview::Preview selection />
        <SectionHead title=tr("Настройки") meta=editing />
        <div class="overlays">
            <List selection />
            <section class="card overlay-settings">{right}</section>
        </div>
    }
}

#[component]
fn List(selection: RwSignal<Selection>) -> impl IntoView {
    let app = App::expect();
    let counter = app.select(|s| s.settings.counter);
    let overlays = app.select(|s| s.overlays.clone());
    let rows = move || {
        overlays
            .get()
            .into_iter()
            .map(|overlay| {
                let id = overlay.id;
                let icon = match overlay.content {
                    Content::Text { .. } => icons::DOC_13,
                    Content::Image { .. } => icons::GALLERY_13,
                };
                view! {
                    <div class="overlay-row" class:selected=move || selection.get() == Selection::Custom(id)>
                        <button type="button" class="overlay-pick" on:click=move |_| selection.set(Selection::Custom(id))>
                            <span class="thumb"><Icon svg=icon /></span>
                            <span class="ellipsis">{overlay.name.clone()}</span>
                        </button>
                        <Switch
                            checked=overlay.enabled
                            label=trf!("Показывать «{}»", overlay.name)
                            on_change=Callback::new(move |on| store::update(app, id, |o| o.enabled = on))
                        />
                    </div>
                }
            })
            .collect_view()
    };
    let empty = move || {
        (overlays.with(Vec::is_empty) && selection.get() != Selection::Draft).then(|| view! {
            <div class="overlay-empty"><b>{tr("Пока пусто")}</b><span>{tr("Добавьте памятку или картинку поверх окон")}</span></div>
        })
    };
    view! {
        <section class="card overlay-list">
            <div class="list-label">{tr("Встроенный")}</div>
            <div class="overlay-row builtin" class:selected=move || selection.get() == Selection::Counter>
                <button type="button" class="overlay-pick" on:click=move |_| selection.set(Selection::Counter)>
                    <span class="thumb"><Icon svg=icons::INBOX_13 /></span>
                    <span class="col">
                        <span>{tr("Счётчик тикетов")}</span>
                        <small>{move || position_name(counter.get().position)}</small>
                    </span>
                </button>
                <Switch
                    checked=Signal::derive(move || counter.get().enabled)
                    label=tr("Показывать счётчик тикетов")
                    on_change=Callback::new(move |on| app.update_settings(|s| s.counter.enabled = on))
                />
            </div>
            <div class="list-label">{tr("Свои")}</div>
            <div class="overlay-rows">
                {move || (selection.get() == Selection::Draft).then(|| view! {
                    <div class="overlay-row selected">
                        <div class="overlay-pick"><span class="thumb"><Icon svg=icons::DOC_13 /></span><span>{tr("Без названия")}</span></div>
                    </div>
                })}
                {rows}
                {empty}
            </div>
        </section>
    }
}

#[component]
fn DeleteDialog(id: u32, name: String, on_close: Callback<()>) -> impl IntoView {
    let app = App::expect();
    let text = trf!(
        "«{}» пропадёт с экрана и из списка. Вернуть его не получится.",
        name
    );
    view! {
        <Modal title=tr("Удалить оверлей?") on_close width=400>
            <p class="modal-text">{text}</p>
            <div class="modal-foot">
                <button type="button" class="btn soft" on:click=move |_| on_close.run(())>{tr("Отмена")}</button>
                <button
                    type="button"
                    class="btn danger"
                    on:click=move |_| {
                        store::remove(app, id);
                        on_close.run(());
                    }
                >
                    {tr("Удалить")}
                </button>
            </div>
        </Modal>
    }
}

/// `86 КБ`.
fn kilobytes(data_url: &str) -> String {
    let base64 = data_url.split_once(',').map_or(0, |(_, data)| data.len());
    trf!("{} КБ", format::number((base64 * 3 / 4).div_ceil(1024) as u64))
}
