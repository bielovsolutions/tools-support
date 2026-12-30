// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

/// Every command the pages can call. Listing them makes Tauri refuse each one to
/// any window that `capabilities/` does not grant it to.
const COMMANDS: &[&str] = &[
    "load",
    "save_settings",
    "add_tickets",
    "sign_in",
    "sign_out",
    "team",
    "update_base",
    "download_app",
    "reset_day",
    "set_day",
    "set_norms",
    "save_overlays",
    "pick_overlay_image",
    "overlay_image",
    "resize_overlay",
    "set_move_mode",
    "close_menu",
    "menu_active",
    "insert_trigger",
    "list_triggers",
    "edit_trigger",
    "delete_triggers",
    "set_recording",
    "import_base",
    "reload_triggers",
    "find_duplicates",
    "resolve_duplicates",
    "load_rules",
    "save_rules",
    "import_rules",
    "export_backup",
    "pick_backup",
    "import_backup",
    "reset_settings",
    "cache_size",
    "clear_cache",
    "open_folder",
    "restart_elevated",
];

fn main() {
    let manifest = tauri_build::AppManifest::new().commands(COMMANDS);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest))
        .expect("tauri build script");
}
