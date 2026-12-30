// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

//! "Today" and "week" cards, shared by the home and tickets pages.

use crate::components::{HourBars, WeekBars};
use crate::context::App;
use crate::format;
use chrono::{NaiveDate, Timelike, Utc};
use leptos::prelude::*;
use ts_core::i18n::{tr, trf};
use ts_core::tickets::{Day, moscow};

/// The current day, hour and week, re-read every time the state changes and once
/// a minute, so the screen rolls over at midnight without a restart.
pub struct Clock {
    pub today: Memo<NaiveDate>,
    pub hour: Memo<usize>,
}

pub fn clock() -> Clock {
    let tick = RwSignal::new(0u32);
    let handle = set_interval_with_handle(
        move || tick.update(|t| *t = t.wrapping_add(1)),
        std::time::Duration::from_secs(20),
    );
    if let Ok(handle) = handle {
        on_cleanup(move || handle.clear());
    }
    let today = Memo::new(move |_| {
        tick.track();
        format::today()
    });
    let hour = Memo::new(move |_| {
        tick.track();
        moscow(Utc::now()).hour() as usize
    });
    Clock { today, hour }
}

#[component]
pub fn TodayCard() -> impl IntoView {
    let app = App::expect();
    let Clock { today, hour } = clock();
    let day: Memo<Day> = Memo::new(move |_| app.state.with(|s| s.ledger.day(today.get())));
    let count = move || format::number(day.with(|d| d.count));
    let rest = move || {
        day.with(|d| match d.norm.checked_sub(d.count) {
            Some(left) if left > 0 => {
                trf!("из {}, осталось {}", format::number(d.norm), format::number(left))
            }
            _ => trf!(
                "норма {} есть, +{}",
                format::number(d.norm),
                format::number(d.count - d.norm)
            ),
        })
    };
    let hours = Signal::derive(move || day.with(|d| d.hours));
    view! {
        <section class="card today-card">
            <div class="card-label">{tr("Тикеты сегодня")}</div>
            <div class="today-value"><b>{count}</b><span>{rest}</span></div>
            <HourBars hours now=hour />
        </section>
    }
}

#[component]
pub fn WeekCard() -> impl IntoView {
    let app = App::expect();
    let Clock { today, .. } = clock();
    let week = Memo::new(move |_| app.state.with(|s| s.ledger.week(today.get())));
    let total = move || format::number(week.with(|w| w.iter().map(|(_, d)| u64::from(d.count)).sum::<u64>()));
    let norm = move || format::number(week.with(|w| w.iter().map(|(_, d)| u64::from(d.norm)).sum::<u64>()));
    view! {
        <section class="card week-card">
            <div class="week-head">
                <span class="card-label">{tr("Неделя")}</span>
                <span><b>{total}</b><span class="t-tertiary">{tr(" из ")} {norm}</span></span>
            </div>
            <WeekBars week today />
        </section>
    }
}

/// Totals of the last 30 days and the change against the 30 days before.
pub struct Month {
    pub days: Memo<Vec<(NaiveDate, u32)>>,
    pub total: Memo<u64>,
    /// Percent, `None` while there is nothing to compare with.
    pub change: Memo<Option<f64>>,
}

pub fn month() -> Month {
    let app = App::expect();
    let Clock { today, .. } = clock();
    let range = move |back: u64| {
        let end = today.get() - chrono::Days::new(back);
        app.state.with(|s| {
            (0..30u64)
                .rev()
                .map(|i| {
                    let date = end - chrono::Days::new(i);
                    (date, s.ledger.day(date).count)
                })
                .collect::<Vec<_>>()
        })
    };
    let sum = |days: &[(NaiveDate, u32)]| days.iter().map(|(_, n)| u64::from(*n)).sum::<u64>();
    let days = Memo::new(move |_| range(0));
    let total = Memo::new(move |_| days.with(|d| sum(d)));
    let change = Memo::new(move |_| {
        let before = sum(&range(30));
        (before > 0).then(|| (total.get() as f64 - before as f64) * 100.0 / before as f64)
    });
    Month { days, total, change }
}
