// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

//! Calls into the Tauri backend through the global `window.__TAURI__` object.
//! <https://v2.tauri.app/start/frontend/leptos>/

use leptos::task::spawn_local;
use serde::Serialize;
use serde::de::DeserializeOwned;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "core"], js_name = invoke, catch)]
    async fn tauri_invoke(command: &str, args: JsValue) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "event"], js_name = listen)]
    async fn tauri_listen(event: &str, handler: &Closure<dyn FnMut(JsValue)>) -> JsValue;

    type Window;

    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "window"], js_name = getCurrentWindow)]
    fn current_window() -> Window;

    #[wasm_bindgen(method, getter)]
    fn label(this: &Window) -> String;

    #[wasm_bindgen(method)]
    async fn minimize(this: &Window);

    #[wasm_bindgen(method)]
    async fn close(this: &Window);
}

fn to_text(value: &JsValue) -> String {
    js_sys::JSON::stringify(value)
        .ok()
        .and_then(|text| text.as_string())
        // Commands without a result resolve to `undefined`.
        .unwrap_or_else(|| "null".into())
}

/// Runs a backend command. Argument names are camelCase, as Tauri expects.
pub async fn invoke<T: DeserializeOwned>(command: &str, args: impl Serialize) -> Result<T, String> {
    let args = serde_json::to_string(&args).map_err(|e| e.to_string())?;
    let args = js_sys::JSON::parse(&args).map_err(|_| "invalid arguments".to_owned())?;
    match tauri_invoke(command, args).await {
        Ok(value) => serde_json::from_str(&to_text(&value)).map_err(|e| format!("{command}: {e}")),
        Err(error) => Err(error.as_string().unwrap_or_else(|| to_text(&error))),
    }
}

/// Calls `handler` for every event with this name, for as long as the page lives.
pub fn listen<T: DeserializeOwned + 'static>(event: &'static str, mut handler: impl FnMut(T) + 'static) {
    let closure = Closure::new(move |message: JsValue| {
        let payload = js_sys::Reflect::get(&message, &JsValue::from_str("payload"));
        if let Some(value) = payload.ok().and_then(|p| serde_json::from_str(&to_text(&p)).ok()) {
            handler(value);
        }
    });
    spawn_local(async move {
        tauri_listen(event, &closure).await;
        closure.forget();
    });
}

pub fn window_label() -> String {
    current_window().label()
}

pub fn minimize_window() {
    spawn_local(async { current_window().minimize().await });
}

/// The main window only hides: the backend keeps it in the tray.
pub fn close_window() {
    spawn_local(async { current_window().close().await });
}
