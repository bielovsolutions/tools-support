// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

use crate::components::Switch;
use crate::context::App;
use leptos::prelude::*;
use serde_json::json;
use ts_core::i18n::tr;
use ts_core::overlay::{Anchor, Position};

#[component]
pub fn Overlays() -> impl IntoView {
    let app = App::expect();
    let counter = app.select(|s| s.settings.counter.enabled);
    let overlays = app.select(|s| s.overlays.clone());
    let save = move |change: &dyn Fn(&mut Vec<ts_core::overlay::Overlay>)| {
        let mut all = overlays.get_untracked();
        change(&mut all);
        app.state.update(|s| s.overlays.clone_from(&all));
        app.run("save_overlays", json!({ "overlays": all }));
    };
    let rows = move || {
        overlays
            .get()
            .into_iter()
            .map(|overlay| {
                let id = overlay.id;
                view! {
                    <div class="menu-toggle" class:off=!overlay.enabled>
                        <span class="ellipsis grow">{overlay.name.clone()}</span>
                        <Switch
                            checked=overlay.enabled
                            label=overlay.name.clone()
                            on_change=Callback::new(move |on| save(&|all| {
                                if let Some(o) = all.iter_mut().find(|o| o.id == id) {
                                    o.enabled = on;
                                }
                            }))
                        />
                    </div>
                }
            })
            .collect_view()
    };
    let reset = move |_| {
        app.update_settings(|s| s.counter.position = Position::default());
        save(&|all| {
            all.iter_mut()
                .for_each(|o| o.position = Position::Anchor(Anchor::TopLeft));
        });
    };
    view! {
        <div class="menu-list">
            <div class="menu-toggle" class:off=move || !counter.get()>
                <span class="grow">{tr("Счётчик тикетов")}</span>
                <Switch checked=counter label=tr("Счётчик тикетов") on_change=Callback::new(move |on| app.update_settings(|s| s.counter.enabled = on)) />
            </div>
            {rows}
        </div>
        <div class="menu-actions">
            <button type="button" class="btn primary grow" on:click=move |_| app.run("set_move_mode", json!({ "on": true, "save": false }))>{tr("Переместить")}</button>
            <button type="button" class="btn" on:click=reset>{tr("Сбросить")}</button>
        </div>
    }
}
