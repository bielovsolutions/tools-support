// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

//! Limits on what the windows may do, and the test that keeps them.

use tauri::plugin::{Builder, TauriPlugin};
use tauri::{Runtime, Url};

/// A window never leaves the interface built into the program.
pub fn navigation<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("guard")
        .on_navigation(|_, url| is_own_page(url))
        .build()
}

fn is_own_page(url: &Url) -> bool {
    match (url.scheme(), url.host_str()) {
        ("tauri", Some("localhost")) | ("http" | "https", Some("tauri.localhost")) => true,
        // The dev server.
        ("http", Some("localhost")) => cfg!(debug_assertions),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tauri::ipc::{CallbackFn, InvokeBody};
    use tauri::test::{INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder};
    use tauri::webview::InvokeRequest;
    use tauri::{WebviewWindow, WebviewWindowBuilder};

    #[test]
    fn only_our_own_pages_open() {
        let own = |url: &str| is_own_page(&url.parse().unwrap());
        assert!(own("http://tauri.localhost/index.html"));
        assert!(!own("https://example.com/"));
        assert!(!own("http://tauri.localhost.example.com/"));
        assert!(!own("file:///C:/page.html"));
    }

    /// Whether the permissions in `capabilities/` let the window call. No command
    /// is registered here, so a permitted call fails later, as "not found".
    fn permitted(window: &WebviewWindow<MockRuntime>, command: &str) -> bool {
        let url = if cfg!(windows) {
            "http://tauri.localhost"
        } else {
            "tauri://localhost"
        };
        let request = InvokeRequest {
            cmd: command.into(),
            callback: CallbackFn(0),
            error: CallbackFn(1),
            url: url.parse().unwrap(),
            body: InvokeBody::default(),
            headers: Default::default(),
            invoke_key: INVOKE_KEY.to_string(),
        };
        let error = get_ipc_response(window, request).expect_err("no handler");
        let error = error.to_string();
        assert!(
            error.contains("not allowed") || error.contains("not found"),
            "{error}"
        );
        !error.contains("not allowed")
    }

    #[test]
    fn each_window_can_call_only_its_own_commands() {
        let app = mock_builder()
            .build(tauri::generate_context!(test = true))
            .unwrap();
        let window = |label| {
            WebviewWindowBuilder::new(&app, label, Default::default())
                .build()
                .unwrap()
        };
        let [main, menu, counter, overlay, stranger] =
            ["main", "menu", "counter", "overlay-3", "other"].map(window);

        for command in ["delete_triggers", "import_backup", "restart_elevated"] {
            assert!(permitted(&main, command), "main {command}");
            for other in [&menu, &counter, &overlay, &stranger] {
                assert!(!permitted(other, command), "{} {command}", other.label());
            }
        }
        assert!(permitted(&menu, "insert_trigger"));
        assert!(!permitted(&main, "insert_trigger"));
        assert!(permitted(&overlay, "resize_overlay"));
        assert!(!permitted(&counter, "save_settings"));
        assert!(!permitted(&stranger, "load"));
    }
}
