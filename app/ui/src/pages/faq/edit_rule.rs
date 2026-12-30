// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

use super::Book;
use crate::components::{Dropdown, Modal};
use leptos::prelude::*;
use ts_core::i18n::tr;
use ts_core::rules::Rule;

const NO_SUBSECTION: &str = "Без подраздела";

#[component]
pub(super) fn EditRule(
    book: Book,
    index: Option<usize>,
    /// Section of the open tab, offered for a new rule.
    preset: Option<String>,
    on_close: Callback<()>,
) -> impl IntoView {
    let initial = book.rules.with_untracked(|b| {
        index
            .and_then(|i| b.rules.get(i).cloned())
            .unwrap_or_else(|| Rule {
                section: preset
                    .or_else(|| b.sections.first().map(|s| s.name.clone()))
                    .unwrap_or_default(),
                ..Rule::default()
            })
    });
    let rule = RwSignal::new(initial.clone());
    let sure = RwSignal::new(false);

    let sections = Signal::derive(move || {
        book.rules
            .with(|b| b.sections.iter().map(|s| s.name.clone()).collect::<Vec<_>>())
    });
    let section_index = Signal::derive(move || {
        sections.with(|all| rule.with(|r| all.iter().position(|s| *s == r.section).unwrap_or(0)))
    });
    let pick_section = Callback::new(move |i: usize| {
        if let Some(name) = sections.with_untracked(|all| all.get(i).cloned()) {
            rule.update(|r| {
                r.section = name;
                r.subsection.clear();
            });
        }
    });
    let subsections = Signal::derive(move || {
        let mut names = vec![tr(NO_SUBSECTION).to_owned()];
        let section = rule.with(|r| r.section.clone());
        book.rules.with(|b| {
            names.extend(
                b.sections
                    .iter()
                    .filter(|s| s.name == section)
                    .flat_map(|s| s.subsections.clone()),
            );
        });
        names
    });
    let subsection_index = Signal::derive(move || {
        subsections.with(|all| rule.with(|r| all.iter().position(|s| *s == r.subsection).unwrap_or(0)))
    });
    let pick_subsection = Callback::new(move |i: usize| {
        let name = subsections
            .with_untracked(|all| all.get(i).filter(|_| i > 0).cloned())
            .unwrap_or_default();
        rule.update(|r| r.subsection = name);
    });

    let area = move |label: &'static str,
                     class: &'static str,
                     value: String,
                     write: fn(&mut Rule, String)| {
        view! {
            <label class="field">
                <span class="label">{label}</span>
                <textarea class=format!("input {class}") on:input=move |ev| rule.update(|r| write(r, event_target_value(&ev)))>{value}</textarea>
            </label>
        }
    };
    let input = |label: &'static str, value: String, write: fn(&mut Rule, String), rule: RwSignal<Rule>| {
        view! {
            <label class="field">
                <span class="label">{label}</span>
                <input class="input" value=value on:input=move |ev| rule.update(|r| write(r, event_target_value(&ev))) />
            </label>
        }
    };
    let ready = move || rule.with(|r| !r.number.trim().is_empty() && !r.text.trim().is_empty());
    let save = move |_| {
        let mut new = rule.get_untracked();
        new.number = new.number.trim().to_owned();
        new.text = new.text.trim().to_owned();
        book.change(|b| {
            if let Some(old) = index.and_then(|i| b.rules.get_mut(i)) {
                *old = new;
            } else {
                // Next to its neighbours, not at the very end.
                let after = b
                    .rules
                    .iter()
                    .rposition(|r| r.section == new.section && r.subsection == new.subsection);
                b.rules.insert(after.map_or(b.rules.len(), |i| i + 1), new);
            }
        });
        on_close.run(());
    };
    let remove = move |_| {
        if !sure.get_untracked() {
            sure.set(true);
            return;
        }
        book.change(|b| {
            if let Some(i) = index
                && i < b.rules.len()
            {
                b.rules.remove(i);
            }
        });
        on_close.run(());
    };
    let title = if index.is_some() {
        tr("Изменить правило")
    } else {
        tr("Новое правило")
    };
    view! {
        <Modal title on_close width=640>
            <div class="rule-place">
                {input(tr("Номер"), initial.number.clone(), |r, v| r.number = v, rule)}
                <div class="field">
                    <span class="label">{tr("Раздел")}</span>
                    <Dropdown options=sections selected=section_index on_pick=pick_section label=tr("Раздел") />
                </div>
                <div class="field">
                    <span class="label">{tr("Подраздел")}</span>
                    <Dropdown options=subsections selected=subsection_index on_pick=pick_subsection label=tr("Подраздел") />
                </div>
            </div>
            {area(tr("Текст правила"), "rule-text", initial.text.clone(), |r, v| r.text = v)}
            {area(tr("Исключение"), "rule-exception", initial.exception.clone(), |r, v| r.exception = v)}
            {input(tr("Примечание"), initial.note.clone(), |r, v| r.note = v, rule)}
            <div class="modal-foot">
                {index.map(|_| view! {
                    <button type="button" class="btn danger left" on:click=remove>
                        {move || if sure.get() { tr("Точно удалить?") } else { tr("Удалить правило") }}
                    </button>
                })}
                <button type="button" class="btn soft" on:click=move |_| on_close.run(())>{tr("Отмена")}</button>
                <button type="button" class="btn primary" disabled=move || !ready() on:click=save>{tr("Сохранить")}</button>
            </div>
        </Modal>
    }
}
