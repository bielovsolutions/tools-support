// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

mod content;

use crate::components::{Icon, PageHead};
use crate::context::App;
use crate::icons;
use content::{ARTICLES, Article, Block};
use leptos::prelude::*;
use ts_core::i18n::{plural, tr, trf};

fn matches(article: &Article, query: &str) -> bool {
    let has = |text: &str| tr(text).to_lowercase().contains(query);
    has(article.title)
        || article.blocks.iter().any(|block| match block {
            Block::Text(t) | Block::Heading(t) | Block::Code(t) => has(t),
            Block::Steps(steps) => steps.iter().any(|s| has(s)),
            Block::Terms(terms) => terms.iter().any(|(term, text)| has(term) || has(text)),
        })
}

fn block(block: &'static Block) -> AnyView {
    match block {
        Block::Text(text) => view! { <p class="doc-text">{tr(text)}</p> }.into_any(),
        Block::Heading(text) => view! { <h3>{tr(text)}</h3> }.into_any(),
        Block::Code(text) => view! { <code class="selectable">{tr(text)}</code> }.into_any(),
        Block::Steps(steps) => {
            let items = steps
                .iter()
                .enumerate()
                .map(|(i, step)| view! { <li><i>{i + 1}</i><span>{tr(step)}</span></li> })
                .collect_view();
            view! { <ol>{items}</ol> }.into_any()
        }
        Block::Terms(terms) => {
            let rows = terms
                .iter()
                .map(|(term, text)| view! { <dt>{tr(term)}</dt><dd>{tr(text)}</dd> })
                .collect_view();
            view! { <dl>{rows}</dl> }.into_any()
        }
    }
}

#[component]
pub fn Documentation() -> impl IntoView {
    let app = App::expect();
    let query = RwSignal::new(String::new());
    let current = RwSignal::new(0usize);
    let found = Memo::new(move |_| {
        let query = query.get().trim().to_lowercase();
        (0..ARTICLES.len())
            .filter(|&i| matches(&ARTICLES[i], &query))
            .collect::<Vec<_>>()
    });
    // A clicked topic stays chosen until the reader scrolls by hand.
    let clicked = RwSignal::new(false);
    let text = NodeRef::<leptos::html::Article>::new();
    // The reading line goes down the view as the page is scrolled, so even the
    // short articles at the end get their turn.
    let follow = move |_| {
        let Some(view) = text
            .try_get_untracked()
            .flatten()
            .filter(|_| clicked.try_get_untracked() == Some(false))
        else {
            return;
        };
        let room = (view.scroll_height() - view.client_height()).max(1);
        let progress = f64::from(view.scroll_top()) / f64::from(room);
        let line =
            view.get_bounding_client_rect().top() + 80.0 + progress * f64::from(view.client_height() - 80);
        let reached = found.with_untracked(|shown| {
            shown
                .iter()
                .copied()
                .take_while(|i| {
                    document()
                        .get_element_by_id(&format!("doc-{i}"))
                        .is_some_and(|section| section.get_bounding_client_rect().top() <= line)
                })
                .last()
        });
        if let Some(index) = reached.filter(|&i| i != current.get_untracked()) {
            current.set(index);
        }
    };
    let open = move |index: usize| {
        clicked.set(true);
        current.set(index);
        if let Some(article) = document().get_element_by_id(&format!("doc-{index}")) {
            article.scroll_into_view();
        }
    };
    let topics = move || {
        found
            .get()
            .into_iter()
            .map(|index| {
                view! {
                    <button type="button" class="topic" aria-current=move || (current.get() == index).then_some("true") on:click=move |_| open(index)>
                        {tr(ARTICLES[index].title)}
                    </button>
                }
            })
            .collect_view()
    };
    let articles = move || {
        let shown = found.get();
        if shown.is_empty() {
            return view! { <p class="doc-text">{tr("Ничего не нашлось. Попробуйте другое слово.")}</p> }
                .into_any();
        }
        shown
            .into_iter()
            .map(|index| {
                let article = &ARTICLES[index];
                view! {
                    <section id=format!("doc-{index}")>
                        <h2>{tr(article.title)}</h2>
                        {article.blocks.iter().map(block).collect_view()}
                    </section>
                }
            })
            .collect_view()
            .into_any()
    };
    let summary = Signal::derive(move || {
        let count = ARTICLES.len() as u64;
        trf!(
            "{} {} о том, как всё работает",
            count,
            plural(count, "раздел|раздела|разделов")
        )
    });
    view! {
        <PageHead title=tr("Документация") summary />
        <div class="toolbar-row">
            <label class="search-field wide">
                <Icon svg=icons::SEARCH_12 />
                <input class="grow" placeholder=tr("Поиск по документации") on:input=move |ev| query.set(event_target_value(&ev)) />
            </label>
            <button
                type="button"
                class="btn"
                on:click=move |_| app.message.set(Some(trf!("Версия {}: первый релиз биндера", app.state.with_untracked(|s| s.version.clone()))))
            >
                {tr("Что нового")}
            </button>
        </div>
        <div class="docs">
            <section class="card topics">
                <div class="topic-list">{topics}</div>
            </section>
            // The card stays whole while the text inside fades at its edges.
            <section class="card article-card">
                <article
                    class="article"
                    node_ref=text
                    on:scroll=follow
                    on:wheel=move |_| clicked.set(false)
                    on:pointerdown=move |_| clicked.set(false)
                    on:keydown=move |_| clicked.set(false)
                >
                    {articles}
                </article>
            </section>
        </div>
    }
}
