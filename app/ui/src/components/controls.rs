// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

use crate::icons;
use crate::motion::sink_on_close;
use leptos::ev;
use leptos::prelude::*;
use leptos::task::spawn_local;
use std::time::Duration;
use ts_core::i18n::tr;
use wasm_bindgen_futures::JsFuture;

#[component]
pub fn Icon(svg: &'static str, #[prop(optional)] class: &'static str) -> impl IntoView {
    view! { <span class=format!("icon {class}") data-motion=motion(svg) inner_html=svg></span> }
}

/// How an icon moves when its button is pointed at (see motion.css).
fn motion(svg: &str) -> &'static str {
    use icons::*;
    match svg {
        ADD_15 | CLOSE_12 | CLOSE_15 | GLYPH_10 | SETTINGS_15 => "turn",
        REFRESH_14 | REFRESH_15 => "spin",
        TRASH_14 => "shake",
        PEN_14 | PIN_14 | PIN_15 => "tilt",
        LEFT_12 | LEFT_13 => "left",
        RIGHT_12 => "right",
        UP_12 | UP_14 => "up",
        DOWN_11 | DOWN_12 => "down",
        CHECK_10 => "",
        _ => "pop",
    }
}

/// The ghost. It closes its eyes and floats when pointed at.
#[component]
pub fn Logo() -> impl IntoView {
    view! { <span class="logo ghost" inner_html=include_str!("../../icons/logo_34.svg")></span> }
}

#[component]
pub fn Switch(
    #[prop(into)] checked: Signal<bool>,
    on_change: Callback<bool>,
    #[prop(into)] label: String,
) -> impl IntoView {
    view! {
        <button
            type="button"
            role="switch"
            class="switch"
            aria-label=label
            aria-checked=move || checked.get().to_string()
            on:click=move |_| on_change.run(!checked.get_untracked())
        ></button>
    }
}

/// Puts `text` on the clipboard and says so for a moment.
#[component]
pub fn CopyButton(text: String) -> impl IntoView {
    let done = RwSignal::new(false);
    let copy = move |_| {
        let promise = window().navigator().clipboard().write_text(&text);
        spawn_local(async move {
            if JsFuture::from(promise).await.is_ok() {
                done.try_set(true);
                set_timeout(
                    move || {
                        done.try_set(false);
                    },
                    Duration::from_secs(2),
                );
            }
        });
    };
    view! {
        <button type="button" class="btn soft" on:click=copy>
            <Icon svg=icons::COPY_14 />
            <span aria-live="polite">{move || if done.get() { tr("Скопировано") } else { tr("Копировать") }}</span>
        </button>
    }
}

#[component]
pub fn Segmented(
    options: Vec<&'static str>,
    #[prop(into)] selected: Signal<usize>,
    on_pick: Callback<usize>,
) -> impl IntoView {
    let buttons = options
        .into_iter()
        .enumerate()
        .map(|(index, text)| {
            view! {
                <button
                    type="button"
                    aria-pressed=move || (selected.get() == index).to_string()
                    on:click=move |_| on_pick.run(index)
                >
                    {text}
                </button>
            }
        })
        .collect_view();
    view! { <div class="segmented">{buttons}</div> }
}

#[component]
pub fn Dropdown(
    #[prop(into)] options: Signal<Vec<String>>,
    #[prop(into)] selected: Signal<usize>,
    on_pick: Callback<usize>,
    #[prop(into)] label: String,
) -> impl IntoView {
    let open = RwSignal::new(false);
    let current = move || options.with(|o| o.get(selected.get()).cloned().unwrap_or_default());
    let list = NodeRef::<leptos::html::Div>::new();
    // Into the top layer, once it is in the page.
    Effect::new(move || {
        if let Some(list) = list.get() {
            // Fails only if it is already shown.
            let _ = list.show_popover();
        }
    });
    let menu = move || {
        open.get().then(|| {
            let items = options
                .get()
                .into_iter()
                .enumerate()
                .map(|(index, text)| {
                    view! {
                        <button
                            type="button"
                            role="option"
                            aria-selected=move || (selected.get() == index).to_string()
                            on:click=move |_| {
                                open.set(false);
                                on_pick.run(index);
                            }
                        >
                            <span>{text}</span>
                            {move || (selected.get() == index).then(|| view! { <Icon svg=icons::CHECK_10 /> })}
                        </button>
                    }
                })
                .collect_view();
            view! {
                <div class="menu-backdrop" on:click=move |_| open.set(false)></div>
                <div class="menu" popover="manual" role="listbox" node_ref=list>{items}</div>
            }
        })
    };
    view! {
        <div class="dropdown">
            <button
                type="button"
                class="select"
                aria-label=label
                aria-expanded=move || open.get().to_string()
                on:click=move |_| open.update(|o| *o = !*o)
            >
                <span class="ellipsis">{current}</span>
                <Icon svg=icons::DOWN_11 />
            </button>
            {menu}
        </div>
    }
}

/// A dialog over the window. Escape and the cross close it.
#[component]
pub fn Modal(
    #[prop(into)] title: Signal<String>,
    on_close: Callback<()>,
    width: u32,
    children: Children,
) -> impl IntoView {
    let handle = window_event_listener(ev::keydown, move |event| {
        if event.key() == "Escape" {
            on_close.run(());
        }
    });
    on_cleanup(move || handle.remove());
    let dialog = NodeRef::new();
    sink_on_close(dialog);
    view! {
        <div class="scrim" node_ref=dialog>
            <div class="modal" role="dialog" aria-modal="true" style:width=format!("{width}px")>
                <div class="modal-head">
                    <h2>{move || title.get()}</h2>
                    <button type="button" class="icon-btn" aria-label=tr("Закрыть") on:click=move |_| on_close.run(())>
                        <Icon svg=icons::CLOSE_12 />
                    </button>
                </div>
                {children()}
            </div>
        </div>
    }
}
