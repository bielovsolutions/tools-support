// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

use super::Fitted;
use crate::context::App;
use crate::pages::clock;
use crate::{format, pages};
use chrono::{NaiveDate, Timelike, Utc};
use leptos::prelude::*;
use std::time::Duration;
use ts_core::i18n::{tr, trf};
use ts_core::keys;
use ts_core::overlay::CounterStyle;
use ts_core::tickets::{Day, moscow};

/// How long the «+1» mark stays.
const MARK: Duration = Duration::from_millis(1500);

#[derive(Debug, Clone, PartialEq)]
pub struct CounterModel {
    pub today: NaiveDate,
    pub day: Day,
    pub week: [(NaiveDate, Day); 7],
    pub add_key: Option<String>,
    pub remove_key: Option<String>,
    /// The last change, while its mark is shown.
    pub delta: Option<i32>,
    /// Minutes to the reset, set only when the countdown should be shown.
    pub minutes_left: Option<u32>,
}

impl CounterModel {
    /// The counter as it looks now.
    pub fn current(app: App, today: NaiveDate) -> Self {
        app.state.with(|s| {
            let hotkeys = &s.settings.hotkeys;
            let day = s.ledger.day(today);
            let now = moscow(Utc::now());
            let minutes = 24 * 60 - (now.hour() * 60 + now.minute());
            let late = s.settings.counter.countdown && minutes <= 60 && day.count < day.norm;
            Self {
                today,
                week: s.ledger.week(today),
                day,
                add_key: hotkeys.ticket_add.map(keys::label),
                remove_key: hotkeys.ticket_remove.map(keys::label),
                delta: None,
                minutes_left: late.then_some(minutes),
            }
        })
    }

    fn reached(&self) -> bool {
        self.day.norm > 0 && self.day.count >= self.day.norm
    }

    /// Share of the norm, 0 to 1.
    fn progress(&self) -> f64 {
        if self.day.norm == 0 {
            return 0.0;
        }
        (f64::from(self.day.count) / f64::from(self.day.norm)).min(1.0)
    }

    fn tone(&self) -> &'static str {
        if self.reached() {
            "success"
        } else if self.minutes_left.is_some() {
            "warning"
        } else {
            "plain"
        }
    }

    fn countdown(&self) -> Option<String> {
        self.minutes_left.map(|m| format!("{}:{:02}", m / 60, m % 60))
    }

    fn status(&self) -> String {
        let Day { count, norm, .. } = self.day;
        if let Some(left) = self.countdown() {
            trf!("до сброса {}", left)
        } else if self.reached() {
            trf!("норма есть, +{}", format::number(count - norm))
        } else if count == 0 {
            tr("новый день").to_owned()
        } else {
            trf!("осталось {}", format::number(norm.saturating_sub(count)))
        }
    }
}

#[component]
pub fn CounterView(
    #[prop(into)] model: Signal<CounterModel>,
    #[prop(into)] style: Signal<CounterStyle>,
    /// Background opacity in percent.
    #[prop(into)]
    opacity: Signal<u8>,
) -> impl IntoView {
    let mark = move || {
        model.with(|m| m.delta).map(|delta| {
            let text = if delta > 0 {
                format!("+{delta}")
            } else {
                format!("−{}", delta.unsigned_abs())
            };
            view! { <span class="mark" class:down={delta < 0}>{text}</span> }
        })
    };
    let count = move || model.with(|m| format::number(m.day.count));
    let norm = move || model.with(|m| format!("/ {}", format::number(m.day.norm)));
    let tone = move || model.with(CounterModel::tone);
    let body = move || {
        match style.get() {
        CounterStyle::Compact => view! {
            <div class="counter compact">
                <span class=move || format!("capsule {}", tone())>
                    <i style:height=move || format!("{:.0}%", model.with(|m| if m.reached() { 100.0 } else { m.progress() * 100.0 }))></i>
                </span>
                <b>{count}</b>
                <span class="norm">{norm}</span>
                {move || model.with(CounterModel::countdown).map(|left| view! { <span class="left">{left}</span> })}
                {mark}
            </div>
        }
        .into_any(),
        style => view! {
            <div class="counter" class:detailed={style == CounterStyle::Detailed}>
                <div class="counter-head">
                    <span>{tr("Тикеты")}</span>
                    <span class=tone>{move || model.with(CounterModel::status)}</span>
                </div>
                <div class="counter-value">
                    <b>{count}</b>
                    <span class="norm">{norm}</span>
                    {mark}
                </div>
                {(style == CounterStyle::Detailed).then(|| view! { <Week model /> })}
            </div>
        }
        .into_any(),
    }
    };
    view! { <div class="hud-panel" style:--panel=move || format!("{}%", opacity.get())>{body}</div> }
}

#[component]
fn Week(model: Signal<CounterModel>) -> impl IntoView {
    let total = move || {
        model.with(|m| {
            let count: u64 = m.week.iter().map(|(_, d)| u64::from(d.count)).sum();
            let norm: u64 = m.week.iter().map(|(_, d)| u64::from(d.norm)).sum();
            trf!("{} из {}", format::number(count), format::number(norm))
        })
    };
    let days = (0..7)
        .map(|index| {
            let today = move || model.with(|m| m.week[index].0 == m.today);
            let height = move || {
                model.with(|m| {
                    let (_, day) = &m.week[index];
                    if day.norm == 0 {
                        0.0
                    } else {
                        (f64::from(day.count) / f64::from(day.norm)).min(1.0) * 100.0
                    }
                })
            };
            let reached = move || model.with(|m| m.week[index].0 == m.today && m.reached());
            view! {
                <div class="counter-day" class:today=today class:reached=reached>
                    <span><i style:height=move || format!("{:.0}%", height())></i></span>
                    <small>{move || model.with(|m| format::weekday(m.week[index].0))}</small>
                </div>
            }
        })
        .collect_view();
    let hint = move |key: Option<String>, what: &'static str| {
        key.map(|key| view! { <b>{key}</b><span>{what}</span> })
    };
    view! {
        <div class="counter-head week-total"><span>{tr("Неделя")}</span><b>{total}</b></div>
        <div class="counter-week">{days}</div>
        <div class="counter-keys">
            {move || hint(model.with(|m| m.add_key.clone()), "+1")}
            {move || hint(model.with(|m| m.remove_key.clone()), "−1")}
        </div>
    }
}

/// The mark after one more change; nothing when the changes cancel out.
fn add_mark(shown: Option<i32>, change: i32) -> Option<i32> {
    Some(shown.unwrap_or(0).saturating_add(change)).filter(|total| *total != 0)
}

/// The counter's own window.
#[component]
pub fn Counter() -> impl IntoView {
    let app = App::expect();
    let pages::Clock { today, .. } = clock();
    let delta = RwSignal::new(None::<i32>);
    let hide = StoredValue::new(None::<TimeoutHandle>);
    // Marks the change between two states of the same day.
    Effect::new(move |previous: Option<(NaiveDate, u32)>| {
        let date = today.get();
        let count = app.state.with(|s| s.ledger.day(date).count);
        if let Some((before_date, before)) = previous
            && app.ready.get_untracked()
            && before_date == date
            && before != count
        {
            let change = i64::from(count) - i64::from(before);
            if let Ok(change) = i32::try_from(change)
                && change.abs() <= 5
            {
                // Quick presses add up, and the mark waits after the last one.
                if let Some(timer) = hide.get_value() {
                    timer.clear();
                }
                delta.set(add_mark(delta.get_untracked(), change));
                hide.set_value(set_timeout_with_handle(move || delta.set(None), MARK).ok());
            }
        }
        (date, count)
    });
    // Re-read every 20 seconds, for the countdown.
    let tick = RwSignal::new(0u32);
    if let Ok(handle) = set_interval_with_handle(
        move || tick.update(|t| *t = t.wrapping_add(1)),
        Duration::from_secs(20),
    ) {
        on_cleanup(move || handle.clear());
    }
    let model = Memo::new(move |_| {
        tick.track();
        CounterModel {
            delta: delta.get(),
            ..CounterModel::current(app, today.get())
        }
    });
    let settings = app.select(|s| s.settings.counter);
    let language = app.select(|s| s.settings.language);
    let changes = Signal::derive(move || {
        model.track();
        settings.track();
        language.track();
    });
    let size = move || format!("{}", f64::from(settings.get().size.percent()) / 100.0);
    view! {
        <Fitted changes>
            <div style:zoom=size>
                {move || {
                    // Drawn anew in another language.
                    language.track();
                    app.ready.get().then(|| view! {
                        <CounterView
                            model
                            style=Signal::derive(move || settings.get().style)
                            opacity=Signal::derive(move || settings.get().opacity)
                        />
                    })
                }}
            </div>
        </Fitted>
    }
}

#[cfg(test)]
mod tests {
    use super::add_mark;

    #[test]
    fn marks_add_up() {
        assert_eq!(add_mark(None, 1), Some(1));
        assert_eq!(add_mark(Some(1), 1), Some(2));
        assert_eq!(add_mark(Some(2), -1), Some(1));
        assert_eq!(add_mark(Some(1), -1), None);
    }
}
