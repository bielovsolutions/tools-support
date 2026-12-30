// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

//! Changes to the overlay list. The screen updates at once; typing is saved
//! when it pauses, so the file is not rewritten on every key.

use crate::context::App;
use leptos::prelude::*;
use serde_json::json;
use std::cell::{Cell, RefCell};
use std::time::Duration;
use ts_core::overlay::Overlay;

const TYPING_PAUSE: Duration = Duration::from_millis(400);

thread_local! {
    /// Kept outside the page, so leaving it does not lose a pending save.
    static PENDING: RefCell<Option<Vec<Overlay>>> = const { RefCell::new(None) };
    static GENERATION: Cell<u32> = const { Cell::new(0) };
}

fn current(app: App) -> Vec<Overlay> {
    PENDING
        .with_borrow(Clone::clone)
        .unwrap_or_else(|| app.state.with_untracked(|s| s.overlays.clone()))
}

fn flush(app: App) {
    if let Some(overlays) = PENDING.take() {
        app.run("save_overlays", json!({ "overlays": overlays }));
    }
}

fn apply(app: App, overlays: Vec<Overlay>) {
    app.state.update(|s| s.overlays.clone_from(&overlays));
    PENDING.set(Some(overlays));
}

pub fn replace(app: App, overlays: Vec<Overlay>) {
    apply(app, overlays);
    flush(app);
}

pub fn update(app: App, id: u32, change: impl FnOnce(&mut Overlay)) {
    let mut overlays = current(app);
    if let Some(overlay) = overlays.iter_mut().find(|o| o.id == id) {
        change(overlay);
        replace(app, overlays);
    }
}

/// Like [`update`], saved once the typing pauses.
pub fn update_typed(app: App, id: u32, change: impl FnOnce(&mut Overlay)) {
    let mut overlays = current(app);
    let Some(overlay) = overlays.iter_mut().find(|o| o.id == id) else {
        return;
    };
    change(overlay);
    apply(app, overlays);
    let generation = GENERATION.get().wrapping_add(1);
    GENERATION.set(generation);
    set_timeout(
        move || {
            if GENERATION.get() == generation {
                flush(app);
            }
        },
        TYPING_PAUSE,
    );
}

pub fn remove(app: App, id: u32) {
    let mut overlays = current(app);
    overlays.retain(|o| o.id != id);
    replace(app, overlays);
}

/// Adds a new overlay and returns its id.
pub fn add(app: App, mut overlay: Overlay) -> u32 {
    let mut overlays = current(app);
    overlay.id = overlays.iter().map(|o| o.id).max().unwrap_or(0) + 1;
    let id = overlay.id;
    overlays.push(overlay);
    replace(app, overlays);
    id
}
