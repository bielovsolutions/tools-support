// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

use crate::components::Modal;
use crate::context::App;
use leptos::prelude::*;
use serde_json::json;
use ts_core::i18n::{plural, tr};
use ts_core::trigger::{Duplicate, Priority};

#[component]
pub fn Duplicates(found: Vec<Duplicate>, on_close: Callback<()>) -> impl IntoView {
    let app = App::expect();
    // Preselects the variant that wins today.
    let base_wins = app
        .state
        .with_untracked(|s| s.settings.priority == Priority::Base);
    let choices: Vec<(Duplicate, RwSignal<bool>)> =
        found.into_iter().map(|d| (d, RwSignal::new(base_wins))).collect();
    let n = choices.len() as u64;
    let title = format!(
        "{} {} {}",
        plural(n, "Найден|Найдено|Найдено"),
        n,
        plural(n, "дубликат|дубликата|дубликатов"),
    );
    let groups = choices
        .iter()
        .map(|(duplicate, keep_base)| {
            let keep_base = *keep_base;
            let option = move |base: bool, origin: &'static str, text: String| {
                view! {
                    <button type="button" class="choice" role="radio" aria-checked=move || (keep_base.get() == base).to_string() on:click=move |_| keep_base.set(base)>
                        <i class="radio"></i>
                        <small>{origin}</small>
                        <span class="ellipsis" title=text>{text.clone()}</span>
                    </button>
                }
            };
            view! {
                <div class="duplicate" role="radiogroup" aria-label=duplicate.word.clone()>
                    <b>{duplicate.word.clone()}</b>
                    {option(true, tr("Базовый"), duplicate.base.clone())}
                    {option(false, tr("Свой"), duplicate.custom.clone())}
                </div>
            }
        })
        .collect_view();
    let apply = move |_| {
        let (keep_base, keep_custom): (Vec<_>, Vec<_>) =
            choices.iter().partition(|(_, keep)| keep.get_untracked());
        let words = |list: Vec<&(Duplicate, RwSignal<bool>)>| {
            list.into_iter().map(|(d, _)| d.word.clone()).collect::<Vec<_>>()
        };
        app.run(
            "resolve_duplicates",
            json!({ "keepBase": words(keep_base), "keepCustom": words(keep_custom) }),
        );
        on_close.run(());
    };
    view! {
        <Modal title on_close width=560>
            <small class="t-tertiary">{tr("Выберите, какой вариант оставить для каждого триггера.")}</small>
            <div class="modal-body col gap8">{groups}</div>
            <div class="modal-foot">
                <button type="button" class="btn soft" on:click=move |_| on_close.run(())>{tr("Отмена")}</button>
                <button type="button" class="btn primary" on:click=apply>{tr("Оставить выбранные")}</button>
            </div>
        </Modal>
    }
}
