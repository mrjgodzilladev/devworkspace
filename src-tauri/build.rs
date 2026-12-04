fn main() {
    #[cfg(feature = "desktop")]
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&[
            "catalog",
            "register",
            "edit",
            "revoke",
            "remove",
            "theme",
            "save_item",
            "backup",
            "stack",
            "git",
            "entries",
            "preview",
            "tools",
            "discover",
            "import",
            "search_files",
            "availability",
            "cancel",
            "clear_history",
        ]),
    ))
    .expect("Tauri configuration");
}
