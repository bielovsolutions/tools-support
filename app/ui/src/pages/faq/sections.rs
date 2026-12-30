// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

//! Creating, renaming and deleting sections and subsections.

use super::Book;
use crate::components::{Dropdown, Icon, Modal};
use crate::icons;
use leptos::prelude::*;
use ts_core::i18n::{plural, tr, trf};
use ts_core::rules::Orphans;

/// A section, or one of its subsections.
#[derive(Debug, Clone, PartialEq)]
struct Place {
    section: String,
    subsection: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
enum Editing {
    Nothing,
    Rename(Place),
    NewSubsection(String),
    NewSection,
}

#[component]
pub(super) fn Sections(book: Book, on_close: Callback<()>) -> impl IntoView {
    let editing = RwSignal::new(Editing::Nothing);
    let deleting = RwSignal::new(None::<Place>);

    let name_input = move |value: String, placeholder: &'static str| {
        let node = NodeRef::<leptos::html::Input>::new();
        Effect::new(move || {
            if let Some(node) = node.get() {
                let _ = node.focus();
                node.select();
            }
        });
        view! {
            <input
                node_ref=node
                class="input"
                maxlength="60"
                value=value
                placeholder=placeholder
                on:keydown=move |event| match event.key().as_str() {
                    "Enter" => {
                        let name = event_target_value(&event);
                        let what = editing.get_untracked();
                        let mut accepted = false;
                        book.change(|b| {
                            accepted = match &what {
                                Editing::Rename(Place { section, subsection: Some(old) }) => b.rename_subsection(section, old, &name),
                                Editing::Rename(Place { section, subsection: None }) => b.rename_section(section, &name),
                                Editing::NewSubsection(section) => b.add_subsection(section, &name),
                                Editing::NewSection => b.add_section(&name),
                                Editing::Nothing => false,
                            };
                        });
                        if !accepted {
                            book.app.message.set(Some(tr("Название пустое или уже занято").into()));
                        } else {
                            editing.set(Editing::Nothing);
                        }
                    }
                    "Escape" => {
                        // Leaves the dialog itself open.
                        event.stop_propagation();
                        editing.set(Editing::Nothing);
                    }
                    _ => {}
                }
            />
        }
    };

    let row = move |place: Place, class: &'static str| {
        let name = place.subsection.clone().unwrap_or_else(|| place.section.clone());
        if editing.get() == Editing::Rename(place.clone()) {
            return view! { <div class=format!("tree-row {class}")>{name_input(name, tr("Название"))}</div> }
                .into_any();
        }
        let rename = place.clone();
        view! {
            <div class=format!("tree-row {class}")>
                <span class="grow ellipsis">{name.clone()}</span>
                <button type="button" class="icon-btn plain" aria-label=trf!("Переименовать «{}»", name) on:click=move |_| editing.set(Editing::Rename(rename.clone()))>
                    <Icon svg=icons::PEN_14 />
                </button>
                <button type="button" class="icon-btn plain" aria-label=trf!("Удалить «{}»", name) on:click=move |_| deleting.set(Some(place.clone()))>
                    <Icon svg=icons::TRASH_14 />
                </button>
            </div>
        }
        .into_any()
    };

    let tree = move || {
        book.rules.with(|b| b.sections.clone())
            .into_iter()
            .map(|section| {
                let name = section.name.clone();
                let head = row(Place { section: name.clone(), subsection: None }, "head");
                let subs = section
                    .subsections
                    .into_iter()
                    .map(|sub| row(Place { section: name.clone(), subsection: Some(sub) }, "sub"))
                    .collect_view();
                let add = if editing.get() == Editing::NewSubsection(name.clone()) {
                    view! { <div class="tree-row sub">{name_input(String::new(), tr("Новый подраздел"))}</div> }.into_any()
                } else {
                    view! {
                        <button type="button" class="tree-add" on:click=move |_| editing.set(Editing::NewSubsection(name.clone()))>
                            <span class="plus">"+"</span>{tr("Подраздел")}
                        </button>
                    }
                    .into_any()
                };
                view! { <div class="tree-section">{head}{subs}{add}</div> }
            })
            .collect_view()
    };

    let dialog = move || {
        deleting
            .get()
            .map(|place| view! { <Delete book place on_close=Callback::new(move |()| deleting.set(None)) /> })
    };
    let close = Callback::new(move |()| {
        if deleting.get_untracked().is_none() {
            on_close.run(());
        }
    });
    view! {
        <Modal title=tr("Разделы и подразделы") on_close=close width=520>
            <div class="modal-body tree">
                {tree}
                {move || (editing.get() == Editing::NewSection).then(|| name_input(String::new(), tr("Новый раздел")))}
            </div>
            <button type="button" class="btn primary wide" on:click=move |_| editing.set(Editing::NewSection)>
                <span class="plus">"+"</span>{tr("Добавить раздел")}
            </button>
        </Modal>
        {dialog}
    }
}

#[component]
fn Delete(book: Book, place: Place, on_close: Callback<()>) -> impl IntoView {
    let Place { section, subsection } = place;
    let count = book
        .rules
        .with_untracked(|b| b.count(&section, subsection.as_deref()));
    // Where the rules can go: every other subsection, or section without them.
    let targets: Vec<(String, String)> = book.rules.with_untracked(|b| {
        b.sections
            .iter()
            .filter(|s| subsection.is_some() || s.name != section)
            .flat_map(|s| {
                let bare = std::iter::once(String::new());
                bare.chain(s.subsections.iter().cloned())
                    .map(|sub| (s.name.clone(), sub))
            })
            .filter(|(s, sub)| !(*s == section && subsection.as_ref() == Some(sub)))
            .collect()
    });
    let labels: Vec<String> = targets
        .iter()
        .map(|(s, sub)| {
            if sub.is_empty() {
                s.clone()
            } else {
                format!("{s} · {sub}")
            }
        })
        .collect();
    let movable = count > 0 && !targets.is_empty();
    let keep = RwSignal::new(movable);
    let target = RwSignal::new(0usize);
    let (kind, gender) = if subsection.is_some() {
        (tr("подраздел"), tr("подразделе"))
    } else {
        (tr("раздел"), tr("разделе"))
    };
    let name = subsection.clone().unwrap_or_else(|| section.clone());
    let text = if count == 0 {
        trf!("В {} «{}» нет правил.", gender, name)
    } else {
        trf!(
            "В {} «{}» {} {}. Что с ними сделать?",
            gender,
            name,
            count,
            plural(count as u64, "правило|правила|правил")
        )
    };
    let option = move |value: bool, label: &'static str| {
        view! {
            <button type="button" class="choice boxed" role="radio" aria-checked=move || (keep.get() == value).to_string() on:click=move |_| keep.set(value)>
                <i class="radio"></i>
                <span>{label}</span>
            </button>
        }
    };
    let apply = {
        move |_| {
            let orphans = match targets.get(target.get_untracked()) {
                Some((s, sub)) if keep.get_untracked() => Orphans::MoveTo(s.clone(), sub.clone()),
                _ => Orphans::Delete,
            };
            book.change(|b| b.delete(&section, subsection.as_deref(), &orphans));
            on_close.run(());
        }
    };
    let labels = Signal::stored(labels);
    view! {
        <Modal title=trf!("Удалить {}?", kind) on_close width=440>
            <p class="modal-text">{text}</p>
            {movable.then(|| view! {
                <div class="col gap6" role="radiogroup">
                    {option(true, tr("Перенести в другой раздел"))}
                    {option(false, tr("Удалить вместе с разделом"))}
                </div>
                <Show when=move || keep.get()>
                    <div class="field">
                        <span class="label">{tr("Куда перенести")}</span>
                        <Dropdown options=labels selected=target on_pick=Callback::new(move |i| target.set(i)) label=tr("Куда перенести") />
                    </div>
                </Show>
            })}
            <div class="modal-foot">
                <button type="button" class="btn soft" on:click=move |_| on_close.run(())>{tr("Отмена")}</button>
                <button type="button" class="btn danger" on:click=apply>{trf!("Удалить {}", kind)}</button>
            </div>
        </Modal>
    }
}
