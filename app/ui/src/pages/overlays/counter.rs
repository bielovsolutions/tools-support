// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

use super::{PositionField, Slider};
use crate::components::{Segmented, Switch};
use crate::context::{App, Route};
use crate::hud::{CounterModel, CounterView};
use crate::pages::clock;
use leptos::prelude::*;
use ts_core::i18n::tr;
use ts_core::overlay::{CounterStyle, Position, SizeStep};

pub const SIZES: [SizeStep; 3] = [SizeStep::Small, SizeStep::Medium, SizeStep::Large];
pub const SIZE_NAMES: [&str; 3] = ["Мелкий", "Средний", "Крупный"];

const STYLES: [(CounterStyle, &str, &str); 3] = [
    (CounterStyle::Compact, "Компактный", "compact"),
    (CounterStyle::Standard, "Стандартный", "standard"),
    (CounterStyle::Detailed, "Подробный", "detailed"),
];

#[component]
pub fn CounterSettings() -> impl IntoView {
    let app = App::expect();
    let today = clock().today;
    let counter = app.select(|s| s.settings.counter);
    let model = Memo::new(move |_| CounterModel::current(app, today.get()));
    let styles = STYLES.map(|(style, name, class)| {
        view! {
            <button
                type="button"
                class="style-option"
                role="radio"
                aria-checked=move || (counter.get().style == style).to_string()
                on:click=move |_| app.update_settings(|s| s.counter.style = style)
            >
                <span class=format!("style-stage {class}") aria-hidden="true">
                    <CounterView model style=Signal::derive(move || style) opacity=90u8 />
                </span>
                <span class="style-name">
                    {move || (counter.get().style == style).then(|| view! { <i class="dot base"></i> })}
                    {tr(name)}
                </span>
            </button>
        }
    });
    let size = Signal::derive(move || SIZES.iter().position(|s| *s == counter.get().size).unwrap_or(1));
    view! {
        <div class="settings-form">
            <div class="field">
                <span class="label">{tr("Вид")}</span>
                <div class="style-options" role="radiogroup">{styles}</div>
            </div>
            <div class="form-row">
                <PositionField
                    position=Signal::derive(move || counter.get().position)
                    on_pick=Callback::new(move |p: Position| app.update_settings(|s| s.counter.position = p))
                />
                <div class="field">
                    <span class="label">{tr("Размер")}</span>
                    <Segmented
                        options=SIZE_NAMES.map(tr).to_vec()
                        selected=size
                        on_pick=Callback::new(move |i: usize| app.update_settings(|s| s.counter.size = SIZES[i]))
                    />
                </div>
            </div>
            <div class="form-row">
                <Slider
                    label=tr("Прозрачность фона")
                    value=Signal::derive(move || counter.get().opacity)
                    on_change=Callback::new(move |v| app.update_settings(|s| s.counter.opacity = v))
                />
                <div class="field">
                    <span class="label">{tr("Конец дня")}</span>
                    <div class="toggle-box">
                        <span>{tr("Отсчёт за час до сброса")}</span>
                        <Switch
                            checked=Signal::derive(move || counter.get().countdown)
                            label=tr("Отсчёт за час до сброса")
                            on_change=Callback::new(move |on| app.update_settings(|s| s.counter.countdown = on))
                        />
                    </div>
                </div>
            </div>
        </div>
        <div class="settings-foot">
            <span>{tr("Изменения применяются сразу")}</span>
            <button type="button" class="btn soft" on:click=move |_| app.route.set(Route::Tickets)>{tr("К тикетам")}</button>
        </div>
    }
}
