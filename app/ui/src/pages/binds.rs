// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

use crate::components::{PageHead, SectionHead};
use crate::context::App;
use leptos::ev;
use leptos::prelude::*;
use serde_json::json;
use ts_core::i18n::{plural, tr, trf};
use ts_core::keys;
use ts_core::settings::{Hotkey, Hotkeys};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Action {
    Add,
    Remove,
    Menu,
}

const ACTIONS: [(Action, &str, &str); 3] = [
    (Action::Add, "+1 тикет", "Добавляет принятый тикет"),
    (Action::Remove, "−1 тикет", "Убирает ошибочный тикет"),
    (Action::Menu, "Быстрое меню", "Открывается поверх любой программы"),
];

fn get(keys: &Hotkeys, action: Action) -> Option<Hotkey> {
    match action {
        Action::Add => keys.ticket_add,
        Action::Remove => keys.ticket_remove,
        Action::Menu => keys.menu_key,
    }
}

fn set(keys: &mut Hotkeys, action: Action, value: Option<Hotkey>) {
    match action {
        Action::Add => keys.ticket_add = value,
        Action::Remove => keys.ticket_remove = value,
        Action::Menu => keys.menu_key = value,
    }
}

fn name_of(action: Action) -> &'static str {
    ACTIONS
        .iter()
        .find(|(a, ..)| *a == action)
        .map_or("", |(_, name, _)| tr(name))
}

fn short_label(hotkey: Hotkey) -> String {
    keys::label(hotkey).replace(" + ", "+")
}

/// What the page is in the middle of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Idle,
    Recording(Action),
    /// The pressed combination already belongs to `owner`.
    Conflict {
        action: Action,
        owner: Action,
        hotkey: Hotkey,
    },
}

#[component]
pub fn Binds() -> impl IntoView {
    let app = App::expect();
    let hotkeys = app.select(|s| s.settings.hotkeys.clone());
    let mode = RwSignal::new(Mode::Idle);
    let assign = move |action: Action, value: Option<Hotkey>| {
        app.update_settings(|s| {
            // One key, one action: the previous owner loses it.
            if value.is_some() {
                for (other, ..) in ACTIONS {
                    if get(&s.hotkeys, other) == value {
                        set(&mut s.hotkeys, other, None);
                    }
                }
            }
            set(&mut s.hotkeys, action, value);
        });
        mode.set(Mode::Idle);
    };

    // Bound keys act in every program, so the hook has to let them through now.
    let recording = Memo::new(move |_| matches!(mode.get(), Mode::Recording(_)));
    Effect::new(move || app.run("set_recording", json!({ "on": recording.get() })));
    on_cleanup(move || app.run("set_recording", json!({ "on": false })));

    let listener = window_event_listener(ev::keydown, move |event| {
        let Mode::Recording(action) = mode.get_untracked() else {
            return;
        };
        // Keeps F5, F7 and the like from acting on the page while recording.
        event.prevent_default();
        match event.code().as_str() {
            "Escape" => mode.set(Mode::Idle),
            "Delete" => assign(action, None),
            code => {
                let Some(key) = keys::vk_from_code(code) else {
                    return;
                };
                let hotkey = Hotkey {
                    key,
                    ctrl: event.ctrl_key(),
                    alt: event.alt_key(),
                    shift: event.shift_key(),
                };
                let owner = hotkeys.with_untracked(|k| {
                    ACTIONS
                        .iter()
                        .map(|(a, ..)| *a)
                        .find(|a| *a != action && get(k, *a) == Some(hotkey))
                });
                match owner {
                    Some(owner) => mode.set(Mode::Conflict {
                        action,
                        owner,
                        hotkey,
                    }),
                    None => assign(action, Some(hotkey)),
                }
            }
        }
    });
    on_cleanup(move || listener.remove());

    let rows = ACTIONS.map(|(action, name, description)| {
        let (name, description) = (tr(name), tr(description));
        let recording = move || mode.get() == Mode::Recording(action);
        let conflict = move || match mode.get() {
            Mode::Conflict { action: a, owner, hotkey } if a == action => Some((owner, hotkey)),
            _ => None,
        };
        let hint = move || {
            if recording() {
                tr("Esc отменяет назначение").to_owned()
            } else if let Some((owner, _)) = conflict() {
                trf!("Уже занята действием «{}»", name_of(owner))
            } else if hotkeys.with(|k| get(k, action)).is_some_and(keys::stops_typing) {
                tr("Эта клавиша перестанет печатать во всех программах. Лучше добавьте Ctrl или Alt").to_owned()
            } else {
                description.to_owned()
            }
        };
        let warns = move || {
            !recording() && conflict().is_none() && hotkeys.with(|k| get(k, action)).is_some_and(keys::stops_typing)
        };
        let buttons = move || {
            conflict().map(|(_, hotkey)| view! {
                <button type="button" class="btn primary slim" on:click=move |_| assign(action, Some(hotkey))>{tr("Заменить")}</button>
                <button type="button" class="btn slim" on:click=move |_| mode.set(Mode::Idle)>{tr("Отменить")}</button>
            })
        };
        let shown = move || match conflict() {
            Some((_, hotkey)) => short_label(hotkey),
            None if recording() => tr("Нажмите клавишу").to_owned(),
            None => hotkeys.with(|k| get(k, action)).map_or_else(|| tr("Не назначено").to_owned(), short_label),
        };
        let empty = move || !recording() && conflict().is_none() && hotkeys.with(|k| get(k, action)).is_none();
        view! {
            <div class="card bind-card">
                <div class="bind-text">
                    <div class="bind-name">{name}</div>
                    <div class="bind-hint" class:t-danger=move || conflict().is_some() class:t-warning=warns>{hint}</div>
                </div>
                <div class="bind-buttons">{buttons}</div>
                <div class="key-field" class:recording=recording>
                    <button
                        type="button"
                        class="key-value"
                        class:t-danger=move || conflict().is_some()
                        class:t-tertiary=move || empty() || recording()
                        aria-label=trf!("Назначить клавишу: {}", name)
                        on:click=move |_| mode.set(Mode::Recording(action))
                    >
                        {shown}
                    </button>
                    {move || if recording() {
                        view! { <span class="kbd">"Esc"</span> }.into_any()
                    } else {
                        view! {
                            <button type="button" class="key-clear" aria-label=trf!("Очистить бинд: {}", name) on:click=move |_| assign(action, None)>"×"</button>
                        }.into_any()
                    }}
                </div>
            </div>
        }
    });

    let assigned =
        Memo::new(move |_| hotkeys.with(|k| ACTIONS.iter().filter(|(a, ..)| get(k, *a).is_some()).count()));
    let summary = Signal::derive(move || {
        trf!(
            "Назначено {} из {} действий · клавиши работают в любой программе",
            assigned.get(),
            ACTIONS.len()
        )
    });
    let busy = Signal::derive(move || {
        let count = hotkeys.with(|k| busy_caps(k).len());
        format!(
            "{count} {}",
            plural(count as u64, "клавиша занята|клавиши заняты|клавиш занято")
        )
    });

    view! {
        <PageHead title=tr("Бинды клавиш") summary />
        <SectionHead title=tr("Обзор") meta=tr("нажмите на поле, чтобы назначить клавишу") />
        <section class="bind-list">{rows}</section>
        <SectionHead title=tr("Клавиатура") meta=busy />
        <div class="binds-body">
            <Keyboard hotkeys mode />
            <div class="home-side">
                <Conflicts mode />
                <HowTo />
            </div>
        </div>
    }
}

type Cap = (&'static str, &'static str, u32);

/// Label, `KeyboardEvent.code` and width of every key, row by row.
const ROWS: [&[Cap]; 6] = [
    &[
        ("Esc", "Escape", 47),
        ("F1", "F1", 47),
        ("F2", "F2", 47),
        ("F3", "F3", 47),
        ("F4", "F4", 47),
        ("F5", "F5", 47),
        ("F6", "F6", 47),
        ("F7", "F7", 47),
        ("F8", "F8", 47),
        ("F9", "F9", 47),
        ("F10", "F10", 47),
        ("F11", "F11", 47),
        ("F12", "F12", 47),
    ],
    &[
        ("`", "Backquote", 40),
        ("1", "Digit1", 40),
        ("2", "Digit2", 40),
        ("3", "Digit3", 40),
        ("4", "Digit4", 40),
        ("5", "Digit5", 40),
        ("6", "Digit6", 40),
        ("7", "Digit7", 40),
        ("8", "Digit8", 40),
        ("9", "Digit9", 40),
        ("0", "Digit0", 40),
        ("-", "Minus", 40),
        ("=", "Equal", 40),
        ("Backspace", "Backspace", 86),
    ],
    &[
        ("Tab", "Tab", 63),
        ("Q", "KeyQ", 40),
        ("W", "KeyW", 40),
        ("E", "KeyE", 40),
        ("R", "KeyR", 40),
        ("T", "KeyT", 40),
        ("Y", "KeyY", 40),
        ("U", "KeyU", 40),
        ("I", "KeyI", 40),
        ("O", "KeyO", 40),
        ("P", "KeyP", 40),
        ("[", "BracketLeft", 40),
        ("]", "BracketRight", 40),
        ("\\", "Backslash", 63),
    ],
    &[
        ("Caps", "CapsLock", 75),
        ("A", "KeyA", 40),
        ("S", "KeyS", 40),
        ("D", "KeyD", 40),
        ("F", "KeyF", 40),
        ("G", "KeyG", 40),
        ("H", "KeyH", 40),
        ("J", "KeyJ", 40),
        ("K", "KeyK", 40),
        ("L", "KeyL", 40),
        (";", "Semicolon", 40),
        ("'", "Quote", 40),
        ("Enter", "Enter", 98),
    ],
    &[
        ("Shift", "ShiftLeft", 98),
        ("Z", "KeyZ", 40),
        ("X", "KeyX", 40),
        ("C", "KeyC", 40),
        ("V", "KeyV", 40),
        ("B", "KeyB", 40),
        ("N", "KeyN", 40),
        ("M", "KeyM", 40),
        (",", "Comma", 40),
        (".", "Period", 40),
        ("/", "Slash", 40),
        ("Shift", "ShiftRight", 121),
    ],
    &[
        ("Ctrl", "ControlLeft", 63),
        ("Win", "MetaLeft", 52),
        ("Alt", "AltLeft", 52),
        ("Space", "Space", 316),
        ("Alt", "AltRight", 52),
        ("Win", "MetaRight", 52),
        ("Ctrl", "ControlRight", 63),
    ],
];

/// Whether this key cap takes part in the combination.
fn uses(hotkey: Hotkey, code: &str) -> bool {
    match code {
        "ControlLeft" => hotkey.ctrl,
        "AltLeft" => hotkey.alt,
        "ShiftLeft" => hotkey.shift,
        _ => keys::vk_from_code(code) == Some(hotkey.key),
    }
}

/// Caps that belong to any bound combination.
fn busy_caps(hotkeys: &Hotkeys) -> Vec<&'static str> {
    let bound: Vec<Hotkey> = ACTIONS.iter().filter_map(|(a, ..)| get(hotkeys, *a)).collect();
    ROWS.iter()
        .flat_map(|row| row.iter())
        .filter(|(_, code, _)| bound.iter().any(|h| uses(*h, code)))
        .map(|(_, code, _)| *code)
        .collect()
}

#[component]
fn Keyboard(hotkeys: Memo<Hotkeys>, mode: RwSignal<Mode>) -> impl IntoView {
    let busy = Memo::new(move |_| hotkeys.with(busy_caps));
    let clash = move |code: &str| matches!(mode.get(), Mode::Conflict { hotkey, .. } if uses(hotkey, code) && keys::vk_from_code(code) == Some(hotkey.key));
    let rows = ROWS
        .map(|row| {
            let caps = row
                .iter()
                .map(|&(label, code, width)| {
                    view! {
                        <span
                            class="cap"
                            class:word={label.chars().count() > 1}
                            class:busy=move || busy.with(|b| b.contains(&code))
                            class:clash=move || clash(code)
                            style:width=format!("{width}px")
                        >
                            {label}
                        </span>
                    }
                })
                .collect_view();
            view! { <div class="cap-row">{caps}</div> }
        })
        .collect_view();
    view! {
        <section class="card keyboard">
            <div class="caps" aria-hidden="true">{rows}</div>
            <div class="keyboard-legend">
                <span><i class="dot base"></i>{tr("Занято")}</span>
                <span><i class="dot free"></i>{tr("Свободно")}</span>
            </div>
        </section>
    }
}

#[component]
fn Conflicts(mode: RwSignal<Mode>) -> impl IntoView {
    let clash = move || match mode.get() {
        Mode::Conflict { hotkey, .. } => Some(short_label(hotkey)),
        _ => None,
    };
    view! {
        <section class="card conflicts">
            <div class="card-label">{tr("Конфликты")}</div>
            <div class="big-value"><b>{move || u8::from(clash().is_some())}</b></div>
            <div class="conflict-status">
                <i class="dot" class:success=move || clash().is_none() class:danger=move || clash().is_some()></i>
                <span>{move || clash().map_or_else(|| tr("Клавиши не пересекаются").to_owned(), |k| trf!("{} назначена дважды", k))}</span>
            </div>
            <p>{tr("Если клавиша занята другим действием, приложение предупредит.")}</p>
        </section>
    }
}

#[component]
fn HowTo() -> impl IntoView {
    view! {
        <section class="card howto">
            <div class="card-label">{tr("Как назначить")}</div>
            <p>{tr("Нажмите на поле, затем клавишу или сочетание.")}</p>
            <div><span class="kbd big">"Ctrl Alt Shift"</span>{tr("можно добавлять")}</div>
            <div><span class="kbd big">"Delete"</span>{tr("очистить бинд")}</div>
            <div><span class="kbd big">"Esc"</span>{tr("отменить")}</div>
        </section>
    }
}
