// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

//! What CSS can't animate alone: things that leave. The rest is in motion.css.

use leptos::html::Div;
use leptos::prelude::*;
use std::time::Duration;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::future_to_promise;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = document, js_name = startViewTransition, catch)]
    fn start_view_transition(change: &js_sys::Function) -> Result<JsValue, JsValue>;
}

/// What is replaced. motion.css says how each of them leaves.
#[derive(Clone, Copy)]
pub enum Part {
    /// Sign-in, first run or the app itself.
    Screen,
    /// A tab.
    Page,
    /// A step of the first run or of the tour.
    Step,
    /// The tour as a whole.
    Tour,
}

impl Part {
    const fn class(self) -> &'static str {
        match self {
            Self::Screen => "leaving-screen",
            Self::Page => "leaving-page",
            Self::Step => "leaving-step",
            Self::Tour => "leaving-tour",
        }
    }

    /// While the root element has the class, the browser takes a picture of the part.
    fn mark(self, on: bool) {
        if let Some(root) = document().document_element() {
            // Only an invalid class name could fail.
            let _ = root.class_list().toggle_with_force(self.class(), on);
        }
    }
}

/// Runs `change`. A picture of the old part dissolves over the new one, which is
/// live at once, so there is never an empty frame in between.
/// <https://developer.mozilla.org/en-US/docs/Web/API/Document/startViewTransition>
pub fn swap(part: Part, change: impl Fn() + Clone + 'static) {
    let replace = {
        let change = change.clone();
        Closure::once_into_js(move || {
            part.mark(false);
            change();
            // The new part is drawn by effects, which run on the next tick.
            future_to_promise(async {
                leptos::task::tick().await;
                Ok(JsValue::UNDEFINED)
            })
        })
    };
    part.mark(true);
    if start_view_transition(replace.unchecked_ref()).is_err() {
        part.mark(false);
        change();
    }
}

/// Longer than `sink` in motion.css.
const SINK: Duration = Duration::from_millis(260);

/// Lets a dialog fade however it is closed: once its owner is gone, a lifeless
/// copy takes its place and sinks.
pub fn sink_on_close(dialog: NodeRef<Div>) {
    on_cleanup(move || {
        let Some(copy) = dialog
            .try_get_untracked()
            .flatten()
            .and_then(|d| d.clone_node_with_deep(true).ok())
            .and_then(|copy| copy.dyn_into::<web_sys::Element>().ok())
        else {
            return;
        };
        let Ok(Some(window)) = document().query_selector(".window") else {
            return;
        };
        // Best effort: without the copy the dialog closes at once.
        let _ = copy.class_list().add_1("sinking");
        let _ = copy.set_attribute("aria-hidden", "true");
        let _ = window.append_child(&copy);
        set_timeout(move || copy.remove(), SINK);
    });
}
