use super::hud;
use crate::core::translate::{Translation, retranslate_fragment};
use tauri::{AppHandle, Manager};

#[tauri::command]
pub fn hide_hud(app: AppHandle) -> Result<(), String> {
    hud::hide_hud(&app).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn resize_hud(app: AppHandle, width: f64, height: f64) -> Result<(), String> {
    hud::resize_hud(&app, width, height).map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn retranslate(app: AppHandle, text: String) -> Result<(), String> {
    hud::show_hud_at_cursor(&app).map_err(|e| e.to_string())?;
    let source = text.trim().to_string();
    let source_for_error = source.clone();
    let app_handle = app.clone();
    let outcome: Result<
        Result<Translation, crate::core::translate::TranslateError>,
        String,
    > = tauri::async_runtime::spawn_blocking(
        move || -> Result<
            Result<Translation, crate::core::translate::TranslateError>,
            String,
        > {
            let state = app_handle.state::<super::app_state::AppState>();
            let diary = state
                .diary
                .lock()
                .map_err(|e| e.to_string())?;
            let provider = state.provider_snapshot();
            Ok(tauri::async_runtime::block_on(retranslate_fragment(
                &source, &diary, &provider,
            )))
        },
    )
    .await
    .map_err(|e| e.to_string())?;
    let outcome = outcome.map_err(|e| e.to_string())?;
    let payload = match outcome {
        Ok(Translation {
            text,
            from_diary,
            source,
        }) => hud::ResultPayload::success(&source, &text, from_diary),
        Err(e) => hud::ResultPayload::failure(&source_for_error, &e.to_string()),
    };
    hud::emit_result(&app, payload).map_err(|e| e.to_string())
}
