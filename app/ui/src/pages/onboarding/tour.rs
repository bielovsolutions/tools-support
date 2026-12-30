// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

//! The tour over the home page: three cards, each pointing at the sidebar.

use crate::context::App;
use crate::motion::{self, Part};
use leptos::ev;
use leptos::prelude::*;
use leptos::task::{spawn_local, tick};
use ts_core::i18n::tr;

struct Card {
    title: &'static str,
    text: &'static str,
}

/// Each card points at the sidebar element with the same index, which the sidebar
/// marks with this class.
const TARGET: &str = ".spotlight";
/// From the top of a card to the tip of its arrow.
const ARROW: f64 = 38.0;

const CARDS: [Card; 3] = [
    Card {
        title: "Триггеры здесь",
        text: "Добавить свой, изменить или удалить можно в этом разделе.",
    },
    Card {
        title: "Тикеты и норма",
        text: "Счёт за сегодня и неделю, норма и история по дням.",
    },
    Card {
        title: "Счётчик поверх окон",
        text: "Включается этим переключателем. Место на экране выбирается в разделе «Оверлеи».",
    },
];

#[component]
pub fn Tour() -> impl IntoView {
    let app = App::expect();
    let close = move || motion::swap(Part::Tour, move || app.guide.set(None));
    let go = move |to: usize| motion::swap(Part::Step, move || app.guide.set(Some(to)));
    let escape = window_event_listener(ev::keydown, move |event| {
        if event.key() == "Escape" && app.guide.get_untracked().is_some() {
            close();
        }
    });
    on_cleanup(move || escape.remove());

    // Holds the last card while there is none, so nothing jumps on the way out.
    let at = Memo::new(move |last: Option<&usize>| {
        app.guide
            .get()
            .map_or_else(|| last.copied().unwrap_or(0), |i| i.min(CARDS.len() - 1))
    });
    // Known only once the sidebar has marked the element, on the next tick.
    let top = RwSignal::new(None::<f64>);
    Effect::new(move || {
        if app.guide.get().is_none() {
            top.set(None);
            return;
        }
        spawn_local(async move {
            tick().await;
            if let Ok(Some(target)) = document().query_selector(TARGET) {
                let place = target.get_bounding_client_rect();
                top.try_set(Some(place.top() + place.height() / 2.0 - ARROW));
            }
        });
    });
    let body = move || {
        let index = at.get();
        let card = &CARDS[index];
        let last = index + 1 == CARDS.len();
        view! {
            <div class="coach-body">
                <b>{tr(card.title)}</b>
                <p>{tr(card.text)}</p>
                <div class="modal-foot">
                    {(!last).then(|| view! {
                        <button type="button" class="btn ghost left" on:click=move |_| close()>{tr("Пропустить")}</button>
                    })}
                    {(index > 0).then(|| view! {
                        <button type="button" class="btn soft" on:click=move |_| go(index - 1)>{tr("Назад")}</button>
                    })}
                    <button type="button" class="btn primary" on:click=move |_| if last { close() } else { go(index + 1) }>
                        {if last { tr("Готово") } else { tr("Далее") }}
                    </button>
                </div>
            </div>
        }
    };
    // One card for the whole tour: it travels, and only its words are replaced.
    let coach = move || {
        let dots = (0..CARDS.len())
            .map(|i| view! { <i class:on=move || i == at.get()></i> })
            .collect_view();
        view! {
            <div class="scrim tour"></div>
            <div class="coach" role="dialog" aria-label=move || tr(CARDS[at.get()].title) style:top=move || format!("{:.0}px", top.get().unwrap_or_default())>
                <div class="coach-head"><small>{move || at.get() + 1} {tr(" из ")} {CARDS.len()}</small><span class="steps">{dots}</span></div>
                {body}
            </div>
        }
    };
    let open = Memo::new(move |_| top.get().is_some());
    move || open.get().then(coach)
}
