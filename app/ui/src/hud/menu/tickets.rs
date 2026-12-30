// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

use crate::context::App;
use crate::format;
use crate::hud::CounterModel;
use crate::pages::clock;
use leptos::prelude::*;
use serde_json::json;
use ts_core::i18n::{tr, trf};

#[component]
pub fn Tickets() -> impl IntoView {
    let app = App::expect();
    let today = clock().today;
    let model = Memo::new(move |_| CounterModel::current(app, today.get()));
    let status = move || {
        model.with(|m| match m.day.norm.checked_sub(m.day.count) {
            Some(left) if left > 0 => trf!("осталось {}", format::number(left)),
            _ => trf!("норма есть, +{}", format::number(m.day.count - m.day.norm)),
        })
    };
    let week = move || {
        model.with(|m| {
            let count: u64 = m.week.iter().map(|(_, d)| u64::from(d.count)).sum();
            let norm: u64 = m.week.iter().map(|(_, d)| u64::from(d.norm)).sum();
            format!("{} / {}", format::number(count), format::number(norm))
        })
    };
    let hint = |key: Option<String>, what: &'static str| {
        key.map(|k| view! { <span class="kbd">{k}</span><span>{what}</span> })
    };
    view! {
        <div class="menu-card today-menu">
            <div class="between"><span>{tr("Сегодня")}</span><span>{status}</span></div>
            <div class="menu-value"><b>{move || model.with(|m| format::number(m.day.count))}</b><span>{move || model.with(|m| format!("/ {}", format::number(m.day.norm)))}</span></div>
        </div>
        <div class="menu-card between week-menu"><span>{tr("За неделю")}</span><b>{week}</b></div>
        <div class="menu-actions">
            <button type="button" class="btn primary grow" on:click=move |_| app.run("add_tickets", json!({ "delta": 1 }))>{tr("+1 тикет")}</button>
            <button type="button" class="btn" on:click=move |_| app.run("add_tickets", json!({ "delta": -1 }))>"−1"</button>
        </div>
        <div class="menu-keys">
            {move || hint(model.with(|m| m.add_key.clone()), tr("добавить"))}
            {move || hint(model.with(|m| m.remove_key.clone()), tr("убрать"))}
        </div>
    }
}
