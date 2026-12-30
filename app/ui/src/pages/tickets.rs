// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

use super::today::{clock, month};
use crate::components::{AreaChart, Icon, Modal, PageHead, SectionHead, Segmented, Shares, Stat, turns};
use crate::context::App;
use crate::{format, icons};
use chrono::{Datelike, Days, NaiveDate};
use leptos::prelude::*;
use serde_json::json;
use ts_core::i18n::{plural, tr, trf};
use ts_core::tickets::{Day, EDITABLE_DAYS, Norms};

/// Day filter, in the order of its buttons.
const ALL: usize = 0;
const DONE: usize = 1;
const SHORT: usize = 2;

/// Rows added by «Показать ещё».
const PAGE: u64 = 14;

/// Parts of the day, as hours.
const PARTS: [(&str, std::ops::Range<usize>); 4] = [
    ("Утро", 6..12),
    ("День", 12..18),
    ("Вечер", 18..24),
    ("Ночь", 0..6),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Dialog {
    None,
    Reset,
    Norms,
}

#[component]
pub fn Tickets() -> impl IntoView {
    let app = App::expect();
    let today = clock().today;
    let day: Memo<Day> = Memo::new(move |_| app.state.with(|s| s.ledger.day(today.get())));
    let week = Memo::new(move |_| app.state.with(|s| s.ledger.week(today.get())));
    let week_total = move || week.with(|w| w.iter().map(|(_, d)| u64::from(d.count)).sum::<u64>());
    let dialog = RwSignal::new(Dialog::None);
    let close = Callback::new(move |()| dialog.set(Dialog::None));
    let filter = RwSignal::new(ALL);
    let view = RwSignal::new(0usize);
    let turn = turns(move || filter.track());
    let summary = Signal::derive(move || {
        day.with(|d| {
            trf!(
                "{} из {} сегодня · {} за неделю · сброс в 00:00 МСК",
                format::number(d.count),
                format::number(d.norm),
                format::number(week_total())
            )
        })
    });
    let add = move |delta: i32| app.run("add_tickets", json!({ "delta": delta }));
    let dialogs = move || match dialog.get() {
        Dialog::None => ().into_any(),
        Dialog::Reset => {
            view! { <ResetDialog count=day.with_untracked(|d| d.count) on_close=close /> }.into_any()
        }
        Dialog::Norms => view! {
            <Modal title=tr("Норма на день") on_close=close width=400>
                <NormRows />
            </Modal>
        }
        .into_any(),
    };
    view! {
        <PageHead title=tr("Тикеты") summary />
        <div class="toolbar-row">
            <Segmented options=vec![tr("Все дни"), tr("Норма есть"), tr("Недобор")] selected=filter on_pick=Callback::new(move |i| filter.set(i)) />
            <span class="grow"></span>
            <button type="button" class="btn ghost" on:click=move |_| dialog.set(Dialog::Reset)>{tr("Сбросить день")}</button>
            <button type="button" class="btn minus" aria-label=tr("Убрать тикет") on:click=move |_| add(-1)>"−1"</button>
            <button type="button" class="btn primary" aria-label=tr("Добавить тикет") on:click=move |_| add(1)>
                <span class="plus">"+"</span>{tr("Тикет")}
            </button>
        </div>
        <Overview day dialog />
        <SectionHead title=tr("По дням") meta=Signal::derive(move || trf!("можно исправить последние {} дней", EDITABLE_DAYS))>
            <div class="view-toggle">
                <Segmented options=vec![tr("Таблица"), tr("График")] selected=view on_pick=Callback::new(move |i| view.set(i)) />
            </div>
        </SectionHead>
        // As tall as the window at least, so a shorter view does not throw the
        // page back up.
        <div class="day-stage" class:turn-a=move || turn.get() % 2 == 1 class:turn-b=move || { turn.get() > 0 && turn.get() % 2 == 0 }>
            <Show when=move || view.get() == 0 fallback=|| view! { <Chart /> }>
                <DaysTable filter />
            </Show>
        </div>
        {dialogs}
    }
}

#[component]
fn Overview(day: Memo<Day>, dialog: RwSignal<Dialog>) -> impl IntoView {
    let app = App::expect();
    let today = clock().today;
    let month = month();
    let (days, total, change) = (month.days, month.total, month.change);
    let parts = Signal::derive(move || {
        let mut sums = [0u64; 4];
        app.state.with(|s| {
            for (date, _) in days.get() {
                let hours = s.ledger.day(date).hours;
                for (sum, (_, range)) in sums.iter_mut().zip(PARTS) {
                    *sum += hours[range].iter().map(|n| u64::from(*n)).sum::<u64>();
                }
            }
        });
        PARTS
            .iter()
            .zip(sums)
            .map(|((name, _), n)| (tr(name).to_owned(), n))
            .collect()
    });
    let share = move || {
        day.with(|d| {
            if d.norm == 0 {
                100
            } else {
                (u64::from(d.count) * 100 / u64::from(d.norm)).min(100)
            }
        })
    };
    let left = move || {
        day.with(|d| match d.norm.checked_sub(d.count) {
            Some(left) if left > 0 => trf!("осталось {}", format::number(left)),
            _ => tr("норма есть").to_owned(),
        })
    };
    let hours = move || {
        let now = day.with(|d| d.hours);
        let top = now.iter().copied().max().unwrap_or(0).max(1);
        now.iter()
            .enumerate()
            .map(|(hour, n)| {
                let height = 12.0 + 84.0 * f64::from(*n) / f64::from(top);
                view! {
                    <i class:some={*n > 0} style:height=format!("{height:.0}px") title=format!("{hour:02}:00 · {n}")></i>
                }
            })
            .collect_view()
    };
    let delta = Signal::derive(move || {
        change.get().map_or_else(String::new, |value| {
            format!(
                "{}{}",
                if value < 0.0 { "−" } else { "+" },
                format::percent(value)
            )
        })
    });
    view! {
        <SectionHead title=tr("Обзор") meta=Signal::derive(move || trf!("{} · последние 30 дней", format::day_month(today.get())))>
            <button type="button" class="link" on:click=move |_| dialog.set(Dialog::Norms)>{tr("Изменить норму")}</button>
        </SectionHead>
        <div class="overview">
            <section class="card hero">
                <div class="hero-head">
                    <span>{tr("Тикеты сегодня")}</span>
                    <span class="hero-pill"><i class="dot"></i>{left}</span>
                </div>
                <div class="hero-bars" aria-hidden="true">{hours}</div>
                <div class="hero-value">
                    <b>{move || format::number(day.with(|d| d.count))}</b>
                    <span>{move || trf!("{}% нормы · из {}", share(), format::number(day.with(|d| d.norm)))}</span>
                </div>
            </section>
            <section class="card share-card">
                <span class="card-label">{tr("Когда приходят тикеты")}</span>
                <Shares items=parts />
            </section>
            <div class="stat-col">
                <WeekStat />
                <Stat label=tr("За 30 дней") value=Signal::derive(move || format::number(total.get())) note=Signal::stored(String::new())>
                    {move || change.get().map(|value| view! {
                        <span class="pill" class:down=value < 0.0>{delta.get()}</span>
                    })}
                </Stat>
            </div>
        </div>
    }
}

/// The total of a week, with arrows to the earlier ones.
#[component]
fn WeekStat() -> impl IntoView {
    let app = App::expect();
    let today = clock().today;
    let back = RwSignal::new(0u64);
    let oldest = Memo::new(move |_| app.state.with(|s| s.ledger.weeks_back(today.get())));
    let week = Memo::new(move |_| {
        let date = today.get() - Days::new(7 * back.get());
        app.state.with(|s| s.ledger.week(date))
    });
    let sum = move |of: fn(&Day) -> u32| {
        format::number(week.with(|w| w.iter().map(|(_, day)| u64::from(of(day))).sum::<u64>()))
    };
    let label = Signal::derive(move || {
        let period = week.with(|w| {
            format!(
                "{} – {}",
                format::day_month_short(w[0].0),
                format::day_month_short(w[6].0)
            )
        });
        if back.get() == 0 {
            trf!("Эта неделя · {}", period)
        } else {
            period
        }
    });
    view! {
        <Stat label value=Signal::derive(move || sum(|d| d.count)) note=Signal::derive(move || trf!("из {}", sum(|d| d.norm)))>
            <span class="week-steps">
                <button
                    type="button"
                    class="icon-btn"
                    aria-label=tr("Предыдущая неделя")
                    title=tr("Предыдущая неделя")
                    disabled=move || { back.get() >= oldest.get() }
                    on:click=move |_| back.update(|n| *n += 1)
                >
                    <Icon svg=icons::LEFT_12 />
                </button>
                <button
                    type="button"
                    class="icon-btn"
                    aria-label=tr("Следующая неделя")
                    title=tr("Следующая неделя")
                    disabled=move || back.get() == 0
                    on:click=move |_| back.update(|n| *n = n.saturating_sub(1))
                >
                    <Icon svg=icons::RIGHT_12 />
                </button>
            </span>
        </Stat>
    }
}

#[component]
fn Chart() -> impl IntoView {
    let days = month().days;
    view! {
        <section class="card dynamics">
            <AreaChart days compact=true />
        </section>
    }
}

/// Days from today backwards; today and the 14 days before can be corrected.
#[component]
fn DaysTable(filter: RwSignal<usize>) -> impl IntoView {
    let app = App::expect();
    let today = clock().today;
    let shown = RwSignal::new(PAGE);
    let editing = RwSignal::new(None::<NaiveDate>);
    let rows = Memo::new(move |_| {
        let now = today.get();
        app.state.with(|s| {
            (0..shown.get())
                .map(|back| {
                    let date = now - Days::new(back);
                    (date, s.ledger.day(date))
                })
                .filter(|(_, day)| match filter.get() {
                    DONE => day.norm > 0 && day.count >= day.norm,
                    SHORT => day.count < day.norm,
                    _ => true,
                })
                .collect::<Vec<_>>()
        })
    });
    let row = move |(date, day): (NaiveDate, Day)| {
        let now = today.get_untracked();
        let editable = date + Days::new(EDITABLE_DAYS) >= now;
        let count = day.count;
        let done = day.norm > 0 && count >= day.norm;
        let fill = if day.norm == 0 {
            100.0
        } else {
            (f64::from(count) * 100.0 / f64::from(day.norm)).min(100.0)
        };
        let (tone, status) = match (done, date == now, count) {
            (true, ..) => ("success", tr("Норма есть")),
            (false, true, _) => ("accent", tr("День идёт")),
            (false, false, 0) => ("off", tr("Нет тикетов")),
            _ => ("warning", tr("Недобор")),
        };
        let note = if date == now {
            tr("Сегодня").to_owned()
        } else if count >= day.norm {
            trf!("сверх нормы: {}", format::number(count - day.norm))
        } else {
            trf!("до нормы не хватило: {}", format::number(day.norm - count))
        };
        let weekday = format::weekday(date);
        let start = move |_| {
            if editable {
                editing.set(Some(date));
            }
        };
        view! {
            <div class="tr" class:selected=move || editing.get() == Some(date)>
                <div class="who">
                    <span class="avatar" class:on=date == now>{weekday}</span>
                    <span class="two">
                        <b>{format::day_month(date)}</b>
                        <small>{note}</small>
                    </span>
                </div>
                <div class="usage">
                    <span class="meter"><i style:width=format!("{fill:.0}%")></i></span>
                    {move || if editing.get() == Some(date) {
                        view! { <DayInput date count editing /> }.into_any()
                    } else {
                        view! { <span>{format::number(count)}</span> }.into_any()
                    }}
                </div>
                <span class="muted">{format::number(day.norm)}</span>
                <span class="status"><i class=format!("dot {tone}")></i>{status}</span>
                <div class="row-actions">
                    {editable.then(|| view! {
                        <button type="button" class="icon-btn plain" aria-label=trf!("Исправить {}", format::day_month(date)) title=tr("Исправить") on:click=start>
                            <Icon svg=icons::PEN_14 />
                        </button>
                    })}
                </div>
            </div>
        }
    };
    view! {
        <section class="card table days-table">
            <div class="tr th"><span>{tr("День#дата")}</span><span>{tr("Тикеты")}</span><span>{tr("Норма")}</span><span>{tr("Статус")}</span><span></span></div>
            <For each=move || rows.get() key=|(date, day)| (*date, day.count, day.norm) children=row />
            {move || rows.with(Vec::is_empty).then(|| view! { <p class="table-empty">{tr("Таких дней нет.")}</p> })}
            <button type="button" class="table-more" on:click=move |_| shown.update(|n| *n += PAGE)>{tr("Показать ещё")}</button>
        </section>
    }
}

#[component]
fn DayInput(date: NaiveDate, count: u32, editing: RwSignal<Option<NaiveDate>>) -> impl IntoView {
    let app = App::expect();
    let input = NodeRef::<leptos::html::Input>::new();
    Effect::new(move || {
        if let Some(input) = input.get() {
            let _ = input.focus();
            input.select();
        }
    });
    view! {
        <input
            node_ref=input
            class="day-input"
            inputmode="numeric"
            maxlength="5"
            value=count.to_string()
            aria-label=tr("Количество тикетов, Enter сохранить, Esc отменить")
            on:keydown=move |event| {
                event.stop_propagation();
                match event.key().as_str() {
                    "Enter" => {
                        if let Ok(count) = event_target_value(&event).trim().parse::<u32>() {
                            app.run("set_day", json!({ "date": date, "count": count }));
                        }
                        editing.set(None);
                    }
                    "Escape" => editing.set(None),
                    _ => {}
                }
            }
            on:blur=move |_| {
                // Also fires while the page is being taken apart, when the signal is gone.
                if editing.try_get_untracked().flatten() == Some(date) {
                    editing.set(None);
                }
            }
        />
    }
}

#[component]
fn ResetDialog(count: u32, on_close: Callback<()>) -> impl IntoView {
    let app = App::expect();
    view! {
        <Modal title=tr("Сбросить день?") on_close width=400>
            <p class="modal-text">
                {trf!("Сегодняшние {} {} обнулятся, и неделя уменьшится на столько же.", format::number(count), plural(count.into(), "тикет|тикета|тикетов"))}
            </p>
            <div class="modal-foot">
                <button type="button" class="btn soft" on:click=move |_| on_close.run(())>{tr("Отмена")}</button>
                <button
                    type="button"
                    class="btn danger"
                    on:click=move |_| {
                        app.run("reset_day", json!({}));
                        on_close.run(());
                    }
                >
                    {tr("Сбросить")}
                </button>
            </div>
        </Modal>
    }
}

#[component]
fn NormRows() -> impl IntoView {
    let app = App::expect();
    let norms = app.select(|s| s.ledger.norms);
    let today = clock().today;
    let group_of_today = move || {
        use chrono::Weekday;
        match today.get().weekday() {
            Weekday::Fri => 1,
            Weekday::Sat | Weekday::Sun => 2,
            _ => 0,
        }
    };
    let rows = [
        (tr("Понедельник – четверг"), 0),
        (tr("Пятница"), 1),
        (tr("Суббота, воскресенье"), 2),
    ]
    .map(|(name, group)| {
        let value = move || {
            let n = norms.get();
            [n.mon_thu, n.friday, n.weekend][group].to_string()
        };
        let save = move |event: web_sys::Event| {
            // Also fires while the dialog is being closed.
            let Some(old) = norms.try_get_untracked() else { return };
            let Ok(number) = event_target_value(&event).trim().parse::<u32>() else {
                // Puts the old number back.
                event_target::<web_sys::HtmlInputElement>(&event).set_value(&value());
                return;
            };
            let mut all = [old.mon_thu, old.friday, old.weekend];
            all[group] = number.min(100_000);
            let new = Norms { mon_thu: all[0], friday: all[1], weekend: all[2] };
            app.run("set_norms", json!({ "norms": new }));
        };
        view! {
            <label class="norm-row" class:active=move || group_of_today() == group>
                <span class="grow">{name}{move || (group_of_today() == group).then(|| view! { <i class="dot accent"></i> })}</span>
                <input inputmode="numeric" maxlength="6" prop:value=value on:change=save />
            </label>
        }
    });
    view! { <div class="col">{rows}</div> }
}
