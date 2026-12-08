use super::app_state::{AppState, provider_from};
use crate::core::settings::{self, AppSettings};
use tauri::{AppHandle, Manager};

#[tauri::command]
pub fn get_settings(app: AppHandle) -> AppSettings {
    let state = app.state::<AppState>();
    let connection = state
        .settings_connection()
        .expect("settings connection opens");
    settings::load(&connection)
}

#[tauri::command]
pub fn save_settings(app: AppHandle, settings: AppSettings) -> Result<(), String> {
    let state = app.state::<AppState>();
    let connection = state.settings_connection().map_err(|e| e.to_string())?;
    settings::save(&connection, &settings).map_err(|e| e.to_string())?;
    state.replace_provider(provider_from(
        &settings.llm_base_url,
        &settings.llm_api_key,
        &settings.llm_model,
    ));
    Ok(())
}
