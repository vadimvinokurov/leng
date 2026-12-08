pub mod core;
pub mod platform;

use platform::app_state::{AppState, provider_from};
use platform::{commands, hotkey, hud};
use tauri::{
    Manager, WindowEvent,
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
};

fn app_support_dir() -> std::path::PathBuf {
    let home = std::env::var_os("HOME").expect("HOME set on macOS");
    std::path::PathBuf::from(home).join("Library/Application Support/leng")
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_nspanel::init())
        .plugin(tauri_plugin_autostart::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let app_handle = app.handle().clone();

            // Permissions are requested up front: without them the silent
            // capture returns nothing, and the hotkey's keyDown monitors
            // never see other apps' keys.
            platform::permissions::prompt_missing_permissions();

            let dir = app_support_dir();
            std::fs::create_dir_all(&dir).expect("create app support dir");
            let db_path = dir.join("leng.db");
            let diary = crate::core::diary::Diary::open(&db_path).expect("open leng diary");
            let settings = crate::core::settings::load(diary.connection());
            app.manage(AppState::new(
                db_path,
                diary,
                provider_from(
                    &settings.llm_base_url,
                    &settings.llm_api_key,
                    &settings.llm_model,
                ),
            ));

            // Tray: menu-bar icon, the app keeps running after its windows close.
            let open = MenuItem::with_id(app, "open", "Settings", true, None::<&str>)?;
            let update = MenuItem::with_id(app, "update", "Check for Updates", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let tray_menu = Menu::with_items(app, &[&open, &update, &quit])?;
            TrayIconBuilder::with_id("leng-tray")
                .icon_templated(platform::tray::tray_icon())
                .tooltip("leng")
                .menu(&tray_menu)
                .show_menu_on_left_click(true)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "open" => {
                        if let Some(window) = app.get_webview_window("main") {
                            let _ = window.show();
                            let _ = window.set_focus();
                        }
                    }
                    "update" => {
                        let handle = app.clone();
                        tauri::async_runtime::spawn(async move {
                            platform::updater::run_update_check(handle).await;
                        });
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .build(app)?;

            hud::setup_hud_panel(&app_handle)?;
            hotkey::install_double_press_trigger(&app_handle);
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event
                && window.label() == "main"
            {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::hide_hud,
            commands::retranslate,
            commands::resize_hud,
            platform::settings_commands::get_settings,
            platform::settings_commands::save_settings
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
