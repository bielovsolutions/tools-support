// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

mod actions;
mod backup;
mod personal;

use super::Account;
use crate::context::SettingsPage;
use leptos::prelude::*;

#[component]
pub fn Settings(page: SettingsPage) -> impl IntoView {
    match page {
        SettingsPage::Account => view! { <Account /> }.into_any(),
        SettingsPage::Personalization => view! { <personal::Personalization /> }.into_any(),
        SettingsPage::Actions => view! { <actions::Actions /> }.into_any(),
        SettingsPage::Backup => view! { <backup::Backup /> }.into_any(),
    }
}

/// A card with a title, a description and one control on the right.
#[component]
pub(super) fn Row(
    title: &'static str,
    #[prop(into)] text: Signal<String>,
    children: Children,
) -> impl IntoView {
    view! {
        <section class="card setting">
            <div class="grow">
                <h2>{title}</h2>
                <p>{move || text.get()}</p>
            </div>
            {children()}
        </section>
    }
}
