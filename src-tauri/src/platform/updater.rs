//! Auto-update checks, wired to the tray's "Check for Updates" item.
//!
//! The updater endpoint and the minisign public key come from
//! `tauri.conf.json` (plugins.updater); the update itself is signed with the
//! private key from the `TAURI_SIGNING_PRIVATE_KEY` secret at build time.

use tauri::AppHandle;
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
use tauri_plugin_updater::UpdaterExt;

/// Checks the configured endpoint for a new version and, with the user's
/// confirmation, downloads, signature-verifies and installs it, then
/// relaunches into the new version. Runs off the main thread: the dialogs
/// block.
pub async fn run_update_check(app: AppHandle) {
    let version = app.package_info().version.to_string();
    let update = match app.updater().map_err(|e| e.to_string()) {
        Ok(updater) => match updater.check().await {
            Ok(Some(update)) => update,
            Ok(None) => {
                show(&app, &format!("leng {} is the latest version.", version));
                return;
            }
            Err(e) => {
                error_dialog(&app, &format!("Update check failed: {e}"));
                return;
            }
        },
        Err(e) => {
            error_dialog(&app, &format!("Updater is not available: {e}"));
            return;
        }
    };

    let confirmed = app
        .dialog()
        .message(format!(
            "Version {} is available (current: {}). Download and install?",
            update.version, version
        ))
        .title("Update available")
        .kind(MessageDialogKind::Info)
        .buttons(MessageDialogButtons::OkCancelCustom(
            "Install".to_string(),
            "Cancel".to_string(),
        ))
        .blocking_show();
    if !confirmed {
        return;
    }

    // Progress is not reported anywhere: the packages are a few MB and the
    // dialog-based feedback is not worth the wiring for now.
    if let Err(e) = update
        .download_and_install(|_chunk, _total| {}, || {})
        .await
    {
        error_dialog(&app, &format!("Update failed: {e}"));
        return;
    }
    app.restart();
}

fn show(app: &AppHandle, message: &str) {
    app.dialog()
        .message(message.to_string())
        .title("Check for updates")
        .kind(MessageDialogKind::Info)
        .blocking_show();
}

fn error_dialog(app: &AppHandle, message: &str) {
    app.dialog()
        .message(message.to_string())
        .title("Check for updates")
        .kind(MessageDialogKind::Error)
        .blocking_show();
}
