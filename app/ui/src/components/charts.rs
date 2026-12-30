// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

use crate::format;
use chrono::{Datelike, NaiveDate};
use leptos::prelude::*;
use ts_core::i18n::{plural, tr};
use ts_core::tickets::Day;
use wasm_bindgen::prelude::*;

/// Smallest visible bar: a pill as tall as it is wide reads as a dot.
const HOUR_MIN: f64 = 16.0;
const HOUR_MAX: f64 = 56.0;

/// Tickets per hour of today.
#[component]
pub fn HourBars(#[prop(into)] hours: Signal<[u32; 24]>, #[prop(into)] now: Signal<usize>) -> impl IntoView {
    let columns = (0..24)
        .map(|hour| {
            let height = move || {
                let all = hours.get();
                let top = all.iter().copied().max().unwrap_or(0).max(1);
                match all[hour] {
                    0 => 0.0,
                    n => HOUR_MIN + (HOUR_MAX - HOUR_MIN) * f64::from(n) / f64::from(top),
                }
            };
            let tooltip = move || {
                let n = hours.get()[hour];
                format!("{hour:02}:00 · {n} {}", plural(n.into(), "тикет|тикета|тикетов"))
            };
            view! {
                <div class="hour" class:now=move || now.get() == hour title=tooltip>
                    <div class="track"><div class="fill" style:height=move || format!("{}px", height())></div></div>
                    <span>{move || (hour % 4 == 0 || now.get() == hour).then(|| format!("{hour:02}"))}</span>
                </div>
            }
        })
        .collect_view();
    view! { <div class="hours">{columns}</div> }
}

/// The seven days of the current week.
#[component]
pub fn WeekBars(
    #[prop(into)] week: Signal<[(NaiveDate, Day); 7]>,
    #[prop(into)] today: Signal<NaiveDate>,
) -> impl IntoView {
    let columns = (0..7)
        .map(|index| {
            let day = move || week.with(|w| w[index].clone());
            let height = move || {
                let top = week.with(|w| {
                    w.iter()
                        .map(|(_, d)| d.count.max(d.norm))
                        .max()
                        .unwrap_or(1)
                        .max(1)
                });
                match day().1.count {
                    0 => 0.0,
                    n => (94.0 * f64::from(n) / f64::from(top)).max(24.0),
                }
            };
            let reached = move || {
                let (_, d) = day();
                d.norm > 0 && d.count >= d.norm
            };
            let count = move || {
                let (date, d) = day();
                (date <= today.get()).then(|| format::number(d.count))
            };
            view! {
                <div class="weekday" class:today=move || day().0 == today.get()>
                    <div class="track">
                        <div class="fill" style:height=move || format!("{}px", height())></div>
                        {move || reached().then(|| view! { <i class="dot reached"></i> })}
                    </div>
                    <span class="name">{move || format::weekday(day().0)}</span>
                    <span class="count" class:empty=move || count().is_none()>
                        {move || count().unwrap_or_else(|| "–".into())}
                    </span>
                </div>
            }
        })
        .collect_view();
    view! { <div class="week">{columns}</div> }
}

/// A round number above `max`, and therefore a readable scale.
fn nice_top(max: u32) -> u64 {
    let max = u64::from(max);
    let mut step = 1u64;
    loop {
        for factor in [1, 2, 5] {
            if factor * step * 3 >= max {
                return factor * step * 3;
            }
        }
        step *= 10;
    }
}

/// Smooth line through the points (Catmull-Rom as cubic Béziers).
fn smooth_path(points: &[(f64, f64)], floor: f64) -> String {
    let Some(&(x, y)) = points.first() else {
        return String::new();
    };
    let mut path = format!("M{x:.1} {y:.1}");
    let at = |i: isize| points[i.clamp(0, points.len() as isize - 1) as usize];
    for i in 0..points.len() as isize - 1 {
        let (p0, p1, p2, p3) = (at(i - 1), at(i), at(i + 1), at(i + 2));
        // Control points are clamped so the curve never dips below zero.
        let c1 = (
            p1.0 + (p2.0 - p0.0) / 6.0,
            (p1.1 + (p2.1 - p0.1) / 6.0).min(floor),
        );
        let c2 = (
            p2.0 - (p3.0 - p1.0) / 6.0,
            (p2.1 - (p3.1 - p1.1) / 6.0).min(floor),
        );
        path.push_str(&format!(
            " C{:.1} {:.1} {:.1} {:.1} {:.1} {:.1}",
            c1.0, c1.1, c2.0, c2.1, p2.0, p2.1
        ));
    }
    path
}

/// Tickets per day with a hover marker.
#[component]
pub fn AreaChart(
    #[prop(into)] days: Signal<Vec<(NaiveDate, u32)>>,
    /// The small variant of the tickets page; otherwise the one of the home page.
    #[prop(optional)]
    compact: bool,
) -> impl IntoView {
    // Plot margins taken from the two charts of the design.
    let (left, right, top_y, floor, height, scale_x, labels_y) = if compact {
        (34.0, 0.0, 12.0, 184.0, 212.0, 0.0, 203.0)
    } else {
        (60.0, 24.0, 47.0, 357.0, 414.0, 24.0, 388.0)
    };
    let hover = RwSignal::new(None::<usize>);
    // Drawn for the width it has at every frame, so folding the sidebar is followed.
    let (frame, measured) = measure_width();
    let width = Memo::new(move |_| measured.get().max(240.0));
    let top = Memo::new(move |_| nice_top(days.with(|d| d.iter().map(|(_, n)| *n).max().unwrap_or(0))));
    let points = Memo::new(move |_| {
        let top = top.get() as f64;
        let width = width.get();
        days.with(|d| {
            let step = (width - left - right) / (d.len().max(2) - 1) as f64;
            d.iter()
                .enumerate()
                .map(|(i, (_, n))| {
                    (
                        left + step * i as f64,
                        floor - (floor - top_y) * f64::from(*n) / top,
                    )
                })
                .collect::<Vec<_>>()
        })
    });
    let line = move || points.with(|p| smooth_path(p, floor));
    let area = move || {
        points.with(|p| match (p.first(), p.last()) {
            (Some(first), Some(last)) => {
                format!(
                    "{} L{:.1} {floor} L{:.1} {floor} Z",
                    smooth_path(p, floor),
                    last.0,
                    first.0
                )
            }
            _ => String::new(),
        })
    };
    let grid = (0..4u64)
        .map(|i| {
            let y = floor - (floor - top_y) * i as f64 / 3.0;
            view! {
                <line class="grid" x1=left y1=y x2=move || width.get() - right y2=y />
                <text class="scale" x=scale_x y=y + 4.0>
                    {move || (i > 0 || !compact).then(|| format::number(top.get() * i / 3))}
                </text>
            }
        })
        .collect_view();
    let pick = move |event: web_sys::MouseEvent| {
        let step = (width.get_untracked() - left - right) / (days.with(Vec::len).max(2) - 1) as f64;
        let index = ((f64::from(event.offset_x()) - left) / step).round().max(0.0) as usize;
        hover.set(Some(index.min(days.with(Vec::len).saturating_sub(1))));
    };
    let marker = move || {
        let index = hover.get()?;
        let (x, y) = points.with(|p| p.get(index).copied())?;
        let (date, count) = days.with(|d| d.get(index).copied())?;
        let (box_width, box_height) = if compact { (132.0, 28.0) } else { (128.0, 50.0) };
        let at_x = (x - if compact { -10.0 } else { 64.0 }).clamp(0.0, width.get() - box_width);
        let above = (y - box_height - 14.0).max(0.0);
        let unit = plural(count.into(), "тикет|тикета|тикетов");
        Some(view! {
            <line class="marker" x1=x y1=y x2=x y2=floor />
            <circle class="point" cx=x cy=y r="4" />
            <foreignObject x=at_x y=above width=box_width height=box_height>
                <div class="tooltip" class:compact=compact>
                    <span>{format::day_month(date)}</span>
                    <b>{format::number(count)} {(!compact).then(|| format!(" {unit}"))}</b>
                </div>
            </foreignObject>
        })
    };
    let labels = move || {
        let width = width.get();
        let step = (width - left - right) / (days.with(Vec::len).max(2) - 1) as f64;
        days.with(|d| {
            let last = d.len().saturating_sub(1);
            (0..d.len())
                .filter(|i| *i == 0 || *i == last || (*i % 5 == 0 && last - *i > 2))
                .map(|i| {
                    let date = d[i].0;
                    let text = if i == 0 { format::day_month_short(date) } else { date.day().to_string() };
                    view! { <text class="scale axis" x=(left + step * i as f64).min(width - 7.0) y=labels_y>{text}</text> }
                })
                .collect_view()
        })
    };
    let fade = format!(
        "<linearGradient id=\"area-fade\" x1=\"0\" y1=\"0\" x2=\"0\" y2=\"1\">\
         <stop offset=\"0\" stop-color=\"#fff\" stop-opacity=\"{}\"/>\
         <stop offset=\"1\" stop-color=\"#fff\" stop-opacity=\"0\"/></linearGradient>",
        if compact { 0.12 } else { 0.14 },
    );
    view! {
        <div class="chart-box" node_ref=frame>
            <svg
                class="area-chart"
                class:compact=compact
                width=move || width.get()
                height=height
                role="img"
                aria-label=tr("График тикетов по дням")
                on:mousemove=pick
                on:mouseleave=move |_| hover.set(None)
            >
                // Written as markup: the view macro would wrap a static <stop> in a <g>.
                <defs inner_html=fade></defs>
                {grid}
                <path d=area fill="url(#area-fade)" />
                <path class="line" d=line />
                {labels}
                {marker}
            </svg>
        </div>
    }
}

/// The width of an element, kept current while the layout around it moves.
fn measure_width() -> (NodeRef<leptos::html::Div>, ReadSignal<f64>) {
    let element = NodeRef::<leptos::html::Div>::new();
    let (width, set_width) = signal(0.0);
    let watched = StoredValue::new_local(None::<(web_sys::ResizeObserver, Closure<dyn FnMut()>)>);
    Effect::new(move || {
        let Some(div) = element.get() else { return };
        let target = div.clone();
        let resized = Closure::<dyn FnMut()>::new(move || {
            let _ = set_width.try_set(f64::from(target.client_width()));
        });
        // Every WebView2 has the observer; without it the chart keeps its minimum.
        if let Ok(observer) = web_sys::ResizeObserver::new(resized.as_ref().unchecked_ref()) {
            observer.observe(&div);
            watched.set_value(Some((observer, resized)));
        }
    });
    on_cleanup(move || {
        watched.try_update_value(|held| {
            if let Some((observer, _)) = held.take() {
                observer.disconnect();
            }
        });
    });
    (element, width)
}

#[cfg(test)]
mod tests {
    use super::nice_top;

    #[test]
    fn scale_is_round_and_never_overflows() {
        assert_eq!(
            [nice_top(0), nice_top(3), nice_top(134), nice_top(151)],
            [3, 3, 150, 300]
        );
        assert!(nice_top(u32::MAX) >= u64::from(u32::MAX));
    }
}
