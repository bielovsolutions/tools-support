// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

mod edit_rule;
mod sections;

use crate::components::{Icon, PageHead, SectionHead};
use crate::context::App;
use crate::{format, icons, ipc};
use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::json;
use ts_core::i18n::{plural, tr, trf};
use ts_core::rules::{DEFAULT_SECTIONS, Rule, RuleBook};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Dialog {
    None,
    /// Index of the rule, or `None` for a new one.
    Rule(Option<usize>),
    Sections,
}

/// Which of the found rules the list shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Only {
    All,
    Exceptions,
    Notes,
}

impl Only {
    fn keeps(self, rule: &Rule) -> bool {
        match self {
            Self::All => true,
            Self::Exceptions => !rule.exception.is_empty(),
            Self::Notes => !rule.note.is_empty(),
        }
    }
}

/// Rules of one section and subsection, in the order of the book.
struct Group {
    section: String,
    subsection: String,
    rules: Vec<(usize, Rule)>,
}

fn grouped(book: &RuleBook, found: &[usize], only: Only) -> Vec<Group> {
    let mut groups: Vec<Group> = Vec::new();
    for (index, rule) in found.iter().filter_map(|&i| book.rules.get(i).map(|r| (i, r))) {
        if !only.keeps(rule) {
            continue;
        }
        let place = |g: &Group| g.section == rule.section && g.subsection == rule.subsection;
        match groups.iter_mut().find(|g| place(g)) {
            Some(group) => group.rules.push((index, rule.clone())),
            None => groups.push(Group {
                section: rule.section.clone(),
                subsection: rule.subsection.clone(),
                rules: vec![(index, rule.clone())],
            }),
        }
    }
    groups
}

fn records(count: usize) -> &'static str {
    plural(count as u64, "запись|записи|записей")
}

/// The rule book as the page shows it, and the way to change it.
#[derive(Clone, Copy)]
struct Book {
    app: App,
    rules: RwSignal<RuleBook>,
}

impl Book {
    fn load(self) {
        spawn_local(async move {
            match ipc::invoke::<RuleBook>("load_rules", json!({})).await {
                Ok(mut book) => {
                    // An empty book still offers the usual three sections.
                    if book.sections.is_empty() {
                        for name in DEFAULT_SECTIONS {
                            book.add_section(tr(name));
                        }
                    }
                    self.rules.try_set(book);
                }
                Err(error) => self.app.message.set(Some(error)),
            }
        });
    }

    fn change(self, edit: impl FnOnce(&mut RuleBook)) {
        self.rules.update(edit);
        let book = self.rules.get_untracked();
        self.app.run("save_rules", json!({ "rules": book }));
    }
}

#[component]
pub fn Faq() -> impl IntoView {
    let app = App::expect();
    let book = Book {
        app,
        rules: RwSignal::new(RuleBook::default()),
    };
    book.load();
    let dialog = RwSignal::new(Dialog::None);
    let close = Callback::new(move |()| dialog.set(Dialog::None));
    // Filled by the Ctrl K search; typing here replaces it.
    let query = app.faq_query;
    on_cleanup(move || query.set(String::new()));
    // The section and, within it, the subsection shown.
    let place = RwSignal::new((None::<String>, None::<String>));
    let only = RwSignal::new(Only::All);
    // A section that was renamed or deleted filters nothing.
    Effect::new(move || {
        let gone = book.rules.with(|b| {
            place.with(|(section, subsection)| {
                section.as_ref().is_some_and(|name| {
                    b.sections.iter().find(|s| s.name == *name).is_none_or(|s| {
                        subsection
                            .as_ref()
                            .is_some_and(|sub| !s.subsections.contains(sub))
                    })
                })
            })
        });
        if gone {
            place.set((None, None));
        }
    });
    let found = Memo::new(move |_| {
        let (section, subsection) = place.get();
        book.rules
            .with(|b| b.search(&query.get(), section.as_deref(), subsection.as_deref()))
    });
    let reset = move || {
        query.set(String::new());
        only.set(Only::All);
        place.set((None, None));
    };
    let import = move |_| {
        spawn_local(async move {
            match ipc::invoke::<bool>("import_rules", json!({})).await {
                Ok(true) => {
                    book.load();
                    app.message.set(Some(tr("Правила загружены").into()));
                }
                Ok(false) => {}
                Err(error) => app.message.set(Some(error)),
            }
        });
    };
    let summary = Signal::derive(move || {
        let count = book.rules.with(|b| b.rules.len());
        let mut line = format!("{} {}", format::number(count as u64), records(count));
        if let Some(date) = book.rules.with(|b| b.updated) {
            line.push_str(&trf!(" · обновлено {}", format::full_date(date)));
        }
        line
    });
    // One card per section, after the card of the whole book.
    let topics = move || {
        book.rules.with(|b| {
            let count = |section: &str, subsection: Option<&str>| {
                b.search("", Some(section), subsection).len()
            };
            let card = |name: Option<String>, title: String, total: usize, subs: Vec<(String, usize)>, foot: String| {
                let mine = name.clone();
                let open = name.clone();
                let on = move || place.with(|p| p.0 == mine);
                let pressed = on.clone();
                let chips = subs
                    .into_iter()
                    .map(|(sub, n)| {
                        let target = (name.clone(), Some(sub.clone()));
                        let chosen = target.clone();
                        view! {
                            <button
                                type="button"
                                class="book-sub"
                                aria-pressed=move || place.with(|p| *p == chosen).to_string()
                                on:click=move |_| place.set(target.clone())
                            >
                                <span class="ellipsis">{sub}</span>
                                <small>{n}</small>
                            </button>
                        }
                    })
                    .collect_view();
                view! {
                    <article class="card book-card" class:on=on>
                        <button
                            type="button"
                            class="book-main"
                            aria-pressed=move || pressed().to_string()
                            on:click=move |_| place.set((open.clone(), None))
                        >
                            <span class="ellipsis">{title}</span>
                            <span class="book-count"><b>{format::number(total as u64)}</b>{records(total)}</span>
                        </button>
                        <div class="book-subs">{chips}</div>
                        {(!foot.is_empty()).then(|| view! { <small class="book-foot">{foot}</small> })}
                    </article>
                }
            };
            let sections = b
                .sections
                .iter()
                .map(|s| {
                    let subs = s
                        .subsections
                        .iter()
                        .map(|sub| (sub.clone(), count(&s.name, Some(sub))))
                        .collect();
                    card(Some(s.name.clone()), s.name.clone(), count(&s.name, None), subs, String::new())
                })
                .collect_view();
            let parts = b.sections.len();
            let inner: usize = b.sections.iter().map(|s| s.subsections.len()).sum();
            let foot = format!(
                "{parts} {} · {inner} {}",
                plural(parts as u64, "раздел|раздела|разделов"),
                plural(inner as u64, "подраздел|подраздела|подразделов"),
            );
            view! { {card(None, tr("Все правила").to_owned(), b.rules.len(), Vec::new(), foot)} {sections} }
        })
    };
    let shown = Signal::derive(move || {
        let count = book.rules.with(|b| {
            found.with(|f| {
                f.iter()
                    .filter(|&&i| b.rules.get(i).is_some_and(|r| only.get().keeps(r)))
                    .count()
            })
        });
        trf!("показано {}", format::number(count as u64))
    });
    let filter = move |value: Only, text: &'static str| {
        view! {
            <button type="button" aria-pressed=move || (only.get() == value).to_string() on:click=move |_| only.set(value)>
                {text}
            </button>
        }
    };
    let row = move |index: usize, rule: Rule| {
        let number = rule.number.clone();
        let copied = format!("{} {}", rule.number, rule.text);
        let copy = move |_| {
            // The clipboard promise is not awaited: there is nothing to do with a refusal.
            let _ = window().navigator().clipboard().write_text(&copied);
            app.message.set(Some(trf!("Пункт {} скопирован", number)));
        };
        view! {
            <article class="rule">
                <span class="rule-number" title=rule.number.clone()>{rule.number.clone()}</span>
                <div class="rule-body">
                    <p class="selectable">{rule.text}</p>
                    {(!rule.exception.is_empty()).then(|| view! {
                        <div class="rule-line"><b class="t-warning">{tr("Исключение")}</b><span class="selectable">{rule.exception}</span></div>
                    })}
                </div>
                <div class="rule-note">
                    {(!rule.note.is_empty()).then(|| view! { <small>{tr("Примечание")}</small><span class="selectable">{rule.note}</span> })}
                </div>
                <div class="rule-actions">
                    <button type="button" class="icon-btn" title=tr("Скопировать пункт") aria-label=trf!("Скопировать пункт {}", rule.number) on:click=copy>
                        <Icon svg=icons::COPY_14 />
                    </button>
                    <button type="button" class="icon-btn" title=tr("Изменить") aria-label=trf!("Изменить правило {}", rule.number) on:click=move |_| dialog.set(Dialog::Rule(Some(index)))>
                        <Icon svg=icons::PEN_14 />
                    </button>
                </div>
            </article>
        }
    };
    let list = move || {
        let groups = book.rules.with(|b| found.with(|f| grouped(b, f, only.get())));
        if groups.is_empty() {
            let empty_book = book.rules.with(|b| b.rules.is_empty());
            let narrowed = !query.with(String::is_empty) || only.get() != Only::All;
            let (title, hint) = if empty_book {
                (
                    tr("Правил пока нет"),
                    tr("Загрузите файл правил или добавьте правило вручную"),
                )
            } else if narrowed {
                (tr("Ничего не нашлось"), tr("Проверьте запрос или уберите фильтр"))
            } else {
                (
                    tr("Здесь пока пусто"),
                    tr("Добавьте первое правило в этот раздел"),
                )
            };
            return view! {
                <div class="card rules-empty">
                    <b>{title}</b>
                    <span>{hint}</span>
                    <div class="rules-empty-actions">
                        {(!empty_book).then(|| view! { <button type="button" class="btn" on:click=move |_| reset()>{tr("Показать все")}</button> })}
                        <button type="button" class="btn primary" on:click=move |_| dialog.set(Dialog::Rule(None))>{tr("Добавить правило")}</button>
                    </div>
                </div>
            }
            .into_any();
        }
        groups
            .into_iter()
            .map(|group| {
                let total = group.rules.len();
                let (title, parent) = if group.subsection.is_empty() {
                    (group.section, String::new())
                } else {
                    (group.subsection, group.section)
                };
                let rows = group
                    .rules
                    .into_iter()
                    .map(|(index, rule)| row(index, rule))
                    .collect_view();
                view! {
                    <section class="card rule-group">
                        <header>
                            <h3>{title}</h3>
                            <span class="grow">{parent}</span>
                            <span>{format!("{total} {}", records(total))}</span>
                        </header>
                        {rows}
                    </section>
                }
            })
            .collect_view()
            .into_any()
    };
    let dialogs = move || match dialog.get() {
        Dialog::None => ().into_any(),
        Dialog::Rule(index) => {
            view! { <edit_rule::EditRule book index preset=place.get_untracked().0 on_close=close /> }
                .into_any()
        }
        Dialog::Sections => view! { <sections::Sections book on_close=close /> }.into_any(),
    };
    view! {
        <PageHead title="FAQ" summary />
        <div class="toolbar-row">
            <label class="search-field wide">
                <Icon svg=icons::SEARCH_12 />
                <input class="grow" placeholder=tr("Поиск по тексту или номеру пункта") prop:value=move || query.get() on:input=move |ev| query.set(event_target_value(&ev)) />
            </label>
            <button type="button" class="btn" on:click=import><Icon svg=icons::REFRESH_14 />{tr("Загрузить файл")}</button>
            <button type="button" class="btn primary" on:click=move |_| dialog.set(Dialog::Rule(None))>
                <span class="plus">"+"</span>{tr("Добавить правило")}
            </button>
        </div>
        <SectionHead title=tr("Разделы") meta=tr("нажмите, чтобы показать только нужное")>
            <button type="button" class="link" on:click=move |_| dialog.set(Dialog::Sections)>{tr("Настроить разделы")}</button>
        </SectionHead>
        <div class="book-cards">{topics}</div>
        <SectionHead title=tr("Правила") meta=shown>
            <div class="view-toggle">
                <div class="segmented" role="group" aria-label=tr("Что показывать")>
                    {filter(Only::All, tr("Все"))}
                    {filter(Only::Exceptions, tr("С исключениями"))}
                    {filter(Only::Notes, tr("С примечаниями"))}
                </div>
            </div>
        </SectionHead>
        {move || {
            // A new box for a new choice, so the list arrives again; typing does not.
            place.track();
            only.track();
            let narrowed = place.get_untracked().0.is_some() || only.get_untracked() != Only::All;
            view! { <div class="rules" class:held=narrowed>{list}</div> }
        }}
        {dialogs}
    }
}
