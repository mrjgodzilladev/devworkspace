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
            "open_external",
            "discover",
            "import",
            "search_files",
            "availability",
            "cancel",
        ]),
    ))
    .expect("Tauri configuration");
}
