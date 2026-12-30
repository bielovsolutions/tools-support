// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

//! Dialogs that change one trigger.

use super::Sets;
use crate::components::Modal;
use crate::format;
use leptos::prelude::*;
use ts_core::i18n::{plural, tr, trf};
use ts_core::trigger::{self, Trigger};

const VARIABLES: [&str; 5] = ["{space}", "%name%", "{Enter}", "{delay N}", "{left N}"];

#[component]
pub(super) fn Edit(sets: Sets, custom: bool, old: Option<Trigger>, on_close: Callback<()>) -> impl IntoView {
    let initial = old.clone().unwrap_or_else(|| Trigger {
        word: String::new(),
        response: String::new(),
        category: None,
    });
    let initial_is_empty = old.is_none();
    let draft = RwSignal::new(initial.clone());
    let warned = RwSignal::new(false);
    let changed = {
        let initial = initial.clone();
        move || draft.with_untracked(|d| *d != initial)
    };
    // Unsaved work is not thrown away by one stray Escape.
    let close = Callback::new(move |()| {
        if changed() && !warned.get_untracked() {
            warned.set(true);
        } else {
            on_close.run(());
        }
    });
    let edit = move |change: &dyn Fn(&mut Trigger)| {
        warned.set(false);
        draft.update(|d| change(d));
    };
    let categories = sets.data.with_untracked(|(base, custom)| {
        let mut names: Vec<String> = base
            .iter()
            .chain(custom)
            .filter_map(|t| t.category.clone())
            .collect();
        names.sort();
        names.dedup();
        names
    });

    // The `autofocus` attribute is ignored for elements added after the load.
    let first = NodeRef::<leptos::html::Input>::new();
    Effect::new(move || {
        if let Some(input) = first.get()
            && initial_is_empty
        {
            let _ = input.focus();
        }
    });
    let area = NodeRef::<leptos::html::Textarea>::new();
    let insert = move |variable: &'static str| {
        let Some(area) = area.get_untracked() else { return };
        // Offsets from the DOM count UTF-16 units.
        let units: Vec<u16> = area.value().encode_utf16().collect();
        let start = area
            .selection_start()
            .ok()
            .flatten()
            .unwrap_or(units.len() as u32) as usize;
        let end = area.selection_end().ok().flatten().unwrap_or(start as u32) as usize;
        let mut text = units[..start.min(units.len())].to_vec();
        text.extend(variable.encode_utf16());
        text.extend_from_slice(&units[end.min(units.len())..]);
        let text = String::from_utf16_lossy(&text);
        edit(&|t| t.response = trigger::from_lines(&text));
        let caret = (start + variable.encode_utf16().count()) as u32;
        area.set_value(&text);
        let _ = area.focus();
        let _ = area.set_selection_range(caret, caret);
    };
    let old_word = old.map(|t| t.word);
    let is_new = old_word.is_none();
    let ready =
        move || draft.with(|d| !d.word.is_empty() && !trigger::to_lines(&d.response).trim().is_empty());
    let save = {
        let old_word = old_word.clone();
        move |_| sets.edit(custom, old_word.clone(), Some(draft.get_untracked()), on_close)
    };
    let remove = old_word.map(|word| {
        let sure = RwSignal::new(false);
        view! {
            <button
                type="button"
                class="btn danger left"
                on:click=move |_| {
                    if sure.get_untracked() {
                        sets.edit(custom, Some(word.clone()), None, on_close);
                    } else {
                        sure.set(true);
                    }
                }
            >
                {move || if sure.get() { tr("Точно удалить?") } else { tr("Удалить") }}
            </button>
        }
    });
    view! {
        <Modal title=if is_new { tr("Новый триггер") } else { tr("Изменить триггер") } on_close=close width=584>
            <label class="field">
                <span class="label">{tr("Триггер")}</span>
                <input
                    class="input"
                    maxlength="64"
                    placeholder=tr("Например, привет")
                    node_ref=first
                    value=initial.word.clone()
                    prop:value=move || draft.with(|d| d.word.clone())
                    on:input=move |ev| {
                        let word: String = event_target_value(&ev).chars().filter(|c| !c.is_whitespace()).collect();
                        edit(&|t| t.word = word.clone());
                    }
                />
            </label>
            <label class="field">
                <span class="label">{tr("Команда#триггера")}</span>
                <textarea
                    class="input command"
                    node_ref=area
                    maxlength="2000"
                    placeholder=tr("Текст, который появится вместо триггера")
                    prop:value=move || draft.with(|d| trigger::to_lines(&d.response))
                    on:input=move |ev| {
                        let text = event_target_value(&ev);
                        edit(&|t| t.response = trigger::from_lines(&text));
                    }
                >
                    {trigger::to_lines(&initial.response)}
                </textarea>
            </label>
            <div class="variables">
                {VARIABLES.map(|v| view! { <button type="button" on:click=move |_| insert(v)>{v}</button> })}
            </div>
            <label class="field">
                <span class="label">{tr("Категория, не обязательно")}</span>
                <input
                    class="input"
                    maxlength="60"
                    list="trigger-categories"
                    value=initial.category.clone()
                    on:input=move |ev| {
                        let name = event_target_value(&ev).replace(['[', ']'], "");
                        let name = (!name.trim().is_empty()).then(|| name.trim().to_owned());
                        edit(&|t| t.category = name.clone());
                    }
                />
                <datalist id="trigger-categories">
                    {categories.into_iter().map(|c| view! { <option value=c></option> }).collect_view()}
                </datalist>
            </label>
            <small class="t-tertiary">
                {if custom {
                    tr("Свой набор: обновление базовых его не меняет.")
                } else {
                    tr("Базовый набор: при загрузке нового файла эта правка заменится.")
                }}
            </small>
            {move || warned.get().then(|| view! { <small class="t-warning">{tr("Есть несохранённые изменения. Закройте ещё раз, чтобы выйти без них.")}</small> })}
            <div class="modal-foot">
                {remove}
                <button type="button" class="btn soft" on:click=move |_| on_close.run(())>{tr("Отмена")}</button>
                <button type="button" class="btn primary" disabled=move || !ready() on:click=save>{tr("Сохранить")}</button>
            </div>
        </Modal>
    }
}

#[component]
pub(super) fn Delete(sets: Sets, custom: bool, word: String, on_close: Callback<()>) -> impl IntoView {
    let set = if custom {
        tr("Свои")
    } else {
        tr("Базовые")
    };
    let text = trf!("«{}» пропадёт из набора «{}».", word, set);
    view! {
        <Modal title=tr("Удалить триггер?") on_close width=400>
            <p class="modal-text">{text}</p>
            {(!custom).then(|| view! { <small class="t-tertiary">{tr("При загрузке нового базового набора он может вернуться.")}</small> })}
            <div class="modal-foot">
                <button type="button" class="btn soft" on:click=move |_| on_close.run(())>{tr("Отмена")}</button>
                <button type="button" class="btn danger" on:click=move |_| sets.edit(custom, Some(word.clone()), None, on_close)>{tr("Удалить")}</button>
            </div>
        </Modal>
    }
}

#[component]
pub(super) fn DeleteMany(sets: Sets, items: Vec<(bool, String)>, on_close: Callback<()>) -> impl IntoView {
    let count = items.len() as u64;
    let text = trf!(
        "Будет удалено: {} {}. Вернуть их можно только из копии файла.",
        format::number(count),
        plural(count, "триггер|триггера|триггеров")
    );
    let from_base = items.iter().any(|(custom, _)| !custom);
    view! {
        <Modal title=tr("Удалить выбранные?") on_close width=400>
            <p class="modal-text">{text}</p>
            {from_base.then(|| view! { <small class="t-tertiary">{tr("Базовые могут вернуться при загрузке нового набора.")}</small> })}
            <div class="modal-foot">
                <button type="button" class="btn soft" on:click=move |_| on_close.run(())>{tr("Отмена")}</button>
                <button type="button" class="btn danger" on:click=move |_| sets.delete_many(items.clone(), on_close)>{tr("Удалить")}</button>
            </div>
        </Modal>
    }
}
