// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

//! The parts every page is built from: header, section titles, overview cards
//! and the pieces of a table.

use crate::format;
use leptos::prelude::*;
use ts_core::i18n::tr;

/// Big title and one line of live figures. The breadcrumb is in the window's
/// top bar, which does not scroll.
#[component]
pub fn PageHead(title: &'static str, #[prop(into)] summary: Signal<String>) -> impl IntoView {
    view! {
        <header class="page-head">
            <h1>{title}</h1>
            <p>{move || summary.get()}</p>
        </header>
    }
}

/// «Обзор · Декабрь», with room for a link or a switch on the right.
#[component]
pub fn SectionHead(
    title: &'static str,
    #[prop(into)] meta: Signal<String>,
    #[prop(optional)] children: Option<Children>,
) -> impl IntoView {
    view! {
        <div class="section-head">
            <h2>{title}</h2>
            <span class="grow">{move || meta.get()}</span>
            {children.map(|c| c())}
        </div>
    }
}

/// Rows a share list shows before the rest are folded into one.
const SHARES: usize = 4;

/// Shares as aligned rows: name, figure and a bar against the largest one.
#[component]
pub fn Shares(#[prop(into)] items: Signal<Vec<(String, u64)>>) -> impl IntoView {
    let rows = move || {
        let mut all = items.get();
        all.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
        if all.len() > SHARES {
            let rest = all.split_off(SHARES - 1).iter().map(|(_, n)| n).sum();
            all.push((tr("Остальные").to_owned(), rest));
        }
        let sum: u64 = all.iter().map(|(_, n)| n).sum::<u64>().max(1);
        let top = all.iter().map(|(_, n)| *n).max().unwrap_or(0).max(1);
        all.into_iter()
            .map(|(name, n)| {
                let width = format!("{}%", n * 100 / top);
                view! {
                    <div class="share-row">
                        <span class="ellipsis">{name}</span>
                        <b>{format::number(n)}</b>
                        <small>{(n * 100 + sum / 2) / sum}"%"</small>
                        <i class="share-bar"><i style:width=width></i></i>
                    </div>
                }
            })
            .collect_view()
    };
    view! { <div class="shares">{rows}</div> }
}

/// A small card with one figure.
#[component]
pub fn Stat(
    #[prop(into)] label: Signal<String>,
    #[prop(into)] value: Signal<String>,
    /// Small text right after the figure.
    #[prop(into)]
    note: Signal<String>,
    #[prop(optional)] children: Option<Children>,
) -> impl IntoView {
    view! {
        <section class="card stat">
            <span class="card-label">{move || label.get()}</span>
            <div class="stat-row">
                <div class="stat-value"><b>{move || value.get()}</b><span>{move || note.get()}</span></div>
                {children.map(|c| c())}
            </div>
        </section>
    }
}

/// Counts the changes of what `read` looks at. A block takes the classes turn-a
/// and turn-b by turns, so it arrives again after every change.
pub fn turns(read: impl Fn() + Send + Sync + 'static) -> Memo<u32> {
    Memo::new(move |seen: Option<&u32>| {
        read();
        seen.map_or(0, |n| n + 1)
    })
}
