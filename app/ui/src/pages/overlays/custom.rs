// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

//! Settings of the user's own overlays, and the form of a new one.

use super::counter::{SIZE_NAMES, SIZES};
use super::{DeleteDialog, PositionField, Selection, Slider, kilobytes, store};
use crate::components::Segmented;
use crate::context::App;
use crate::hud::image_url;
use crate::ipc;
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::json;
use ts_core::i18n::tr;
use ts_core::overlay::{Anchor, Background, Content, Overlay, Position, SizeStep};

const BACKGROUNDS: [Background; 3] = [Background::Standard, Background::Translucent, Background::None];
const SCALES: [u16; 3] = [75, 100, 150];
const NAME_LIMIT: &str = "40";

/// A change to the overlay, and whether it comes from typing.
type Edit = (Box<dyn FnOnce(&mut Overlay) + Send>, bool);

/// Asks for a picture and hands its name to `then`.
fn pick_image(app: App, then: impl FnOnce(String) + 'static) {
    spawn_local(async move {
        match ipc::invoke::<Option<String>>("pick_overlay_image", json!({})).await {
            Ok(Some(file)) => then(file),
            Ok(None) => {}
            Err(error) => app.message.set(Some(error)),
        }
    });
}

/// The fields shared by an existing overlay and a new one.
#[component]
fn Fields(
    #[prop(into)] overlay: Signal<Overlay>,
    /// Applies a change; `true` marks typing, which may be saved later.
    change: Callback<Edit>,
) -> impl IntoView {
    let app = App::expect();
    // Typed fields keep their own copy, so a state update can't move the caret.
    let name = RwSignal::new(overlay.with_untracked(|o| o.name.clone()));
    let text = RwSignal::new(overlay.with_untracked(|o| match &o.content {
        Content::Text { text, .. } => text.clone(),
        Content::Image { .. } => String::new(),
    }));
    // Also called after the file dialog, when the form may be gone.
    let set = move |edit: Box<dyn FnOnce(&mut Overlay) + Send>| {
        change.try_run((edit, false));
    };
    let is_image = Memo::new(move |_| overlay.with(|o| matches!(o.content, Content::Image { .. })));
    let file = Memo::new(move |_| {
        overlay.with(|o| match &o.content {
            Content::Image { file, .. } => file.clone(),
            Content::Text { .. } => String::new(),
        })
    });
    let url = image_url(file);
    let dimensions = RwSignal::new(String::new());
    let choose = move || {
        pick_image(app, move |file| {
            set(Box::new(move |o| {
                let scale = match o.content {
                    Content::Image { scale, .. } => scale,
                    Content::Text { .. } => 100,
                };
                o.content = Content::Image { file, scale };
            }));
        });
    };
    let kind = Signal::derive(move || usize::from(is_image.get()));
    let pick_kind = Callback::new(move |index: usize| {
        if index == 1 && !is_image.get_untracked() {
            choose();
        } else if index == 0 && is_image.get_untracked() {
            let text = text.get_untracked();
            set(Box::new(move |o| {
                o.content = Content::Text {
                    text,
                    size: SizeStep::default(),
                }
            }));
        }
    });
    let background = Signal::derive(move || {
        overlay.with(|o| BACKGROUNDS.iter().position(|b| *b == o.background).unwrap_or(0))
    });
    let size = Signal::derive(move || {
        overlay.with(|o| match &o.content {
            Content::Text { size, .. } => SIZES.iter().position(|s| s == size).unwrap_or(1),
            Content::Image { scale, .. } => SCALES.iter().position(|s| s == scale).unwrap_or(1),
        })
    });
    let content = move || {
        if is_image.get() {
            view! {
                <div class="field">
                    <span class="label">{tr("Картинка")}</span>
                    <div class="picture-box">
                        <span class="thumb">
                            <Show when=move || !url.with(String::is_empty)>
                                <img
                                    src=move || url.get()
                                    alt=""
                                    on:load=move |ev| {
                                        let image = event_target::<web_sys::HtmlImageElement>(&ev);
                                        dimensions.set(format!("{} × {}", image.natural_width(), image.natural_height()));
                                    }
                                />
                            </Show>
                        </span>
                        <span class="grow col">
                            <b class="ellipsis">{move || file.get()}</b>
                            <small>{move || url.with(|u| if u.is_empty() { String::new() } else { format!("{}, {}", dimensions.get(), kilobytes(u)) })}</small>
                        </span>
                        <button type="button" class="btn soft" on:click=move |_| choose()>{tr("Заменить")}</button>
                    </div>
                </div>
            }
            .into_any()
        } else {
            view! {
                <label class="field">
                    <span class="label">{tr("Текст")}</span>
                    <textarea
                        class="input note-text"
                        maxlength="600"
                        placeholder=tr("Что показывать поверх окон")
                        prop:value=move || text.get()
                        on:input=move |ev| {
                            let value = event_target_value(&ev);
                            text.set(value.clone());
                            change.run((Box::new(move |o| {
                                if let Content::Text { text, .. } = &mut o.content {
                                    *text = value;
                                }
                            }), true));
                        }
                    ></textarea>
                </label>
            }
            .into_any()
        }
    };
    view! {
        <div class="form-row three">
            <label class="field">
                <span class="label">{tr("Название")}</span>
                <input
                    class="input"
                    maxlength=NAME_LIMIT
                    placeholder=tr("Например, «Карта зон»")
                    prop:value=move || name.get()
                    on:input=move |ev| {
                        let value = event_target_value(&ev);
                        name.set(value.clone());
                        change.run((Box::new(move |o| o.name = value), true));
                    }
                />
            </label>
            <div class="field">
                <span class="label">{tr("Тип")}</span>
                <Segmented options=vec![tr("Текст"), tr("Картинка")] selected=kind on_pick=pick_kind />
            </div>
            <div class="field">
                <span class="label">{tr("Фон")}</span>
                <Segmented
                    options=vec![tr("Стандарт"), tr("Прозрачный"), tr("Без фона")]
                    selected=background
                    on_pick=Callback::new(move |i: usize| set(Box::new(move |o| o.background = BACKGROUNDS[i])))
                />
            </div>
        </div>
        {content}
        <div class="form-row">
            <PositionField
                position=Signal::derive(move || overlay.with(|o| o.position))
                on_pick=Callback::new(move |p: Position| set(Box::new(move |o| o.position = p)))
            />
            <div class="field">
                <span class="label">{move || if is_image.get() { tr("Масштаб") } else { tr("Размер текста") }}</span>
                {move || {
                    let options = if is_image.get() { vec!["75%", "100%", "150%"] } else { SIZE_NAMES.map(tr).to_vec() };
                    view! {
                        <Segmented
                            options
                            selected=size
                            on_pick=Callback::new(move |i: usize| set(Box::new(move |o| match &mut o.content {
                                Content::Text { size, .. } => *size = SIZES[i],
                                Content::Image { scale, .. } => *scale = SCALES[i],
                            })))
                        />
                    }
                }}
            </div>
        </div>
        <Slider
            label=tr("Прозрачность")
            value=Signal::derive(move || overlay.with(|o| o.opacity))
            on_change=Callback::new(move |v| set(Box::new(move |o| o.opacity = v)))
        />
    }
}

#[component]
pub fn CustomSettings(id: u32) -> impl IntoView {
    let app = App::expect();
    let found = app
        .state
        .with_untracked(|s| s.overlays.iter().find(|o| o.id == id).cloned());
    found.map(|initial| {
        let name = initial.name.clone();
        let overlay = Signal::derive(move || {
            app.state.with(|s| s.overlays.iter().find(|o| o.id == id).cloned()).unwrap_or_else(|| initial.clone())
        });
        let change = Callback::new(move |(edit, typed): Edit| {
            if typed {
                store::update_typed(app, id, edit);
            } else {
                store::update(app, id, edit);
            }
        });
        let confirm = RwSignal::new(false);
        let close = Callback::new(move |()| confirm.set(false));
        view! {
            <div class="settings-form"><Fields overlay change /></div>
            <div class="settings-foot">
                <button type="button" class="btn danger" on:click=move |_| confirm.set(true)>{tr("Удалить оверлей")}</button>
                <span>{tr("Изменения применяются сразу")}</span>
            </div>
            {move || confirm.get().then(|| {
                let current = overlay.with_untracked(|o| o.name.clone());
                let name = if current.is_empty() { name.clone() } else { current };
                view! { <DeleteDialog id name on_close=close /> }
            })}
        }
    })
}

#[component]
pub fn Draft(selection: RwSignal<Selection>) -> impl IntoView {
    let app = App::expect();
    let draft = RwSignal::new(Overlay::new_text(0, String::new()));
    draft.update(|o| o.position = Position::Anchor(Anchor::TopLeft));
    let change = Callback::new(move |(edit, _): Edit| draft.update(|o| edit(o)));
    // What is still missing, if anything.
    let missing = move || {
        draft.with(|o| {
            if o.name.trim().is_empty() {
                Some(tr("Введите название, чтобы создать"))
            } else if matches!(&o.content, Content::Text { text, .. } if text.trim().is_empty()) {
                Some(tr("Добавьте текст или картинку, чтобы создать"))
            } else {
                None
            }
        })
    };
    let create = move |_| {
        let mut overlay = draft.get_untracked();
        overlay.name = overlay.name.trim().to_owned();
        selection.set(Selection::Custom(store::add(app, overlay)));
    };
    view! {
        <div class="settings-form"><Fields overlay=draft change /></div>
        <div class="settings-foot">
            <span>{missing}</span>
            <button type="button" class="btn soft" on:click=move |_| selection.set(Selection::Counter)>{tr("Отмена")}</button>
            <button type="button" class="btn primary" disabled=move || missing().is_some() on:click=create>{tr("Создать")}</button>
        </div>
    }
}
