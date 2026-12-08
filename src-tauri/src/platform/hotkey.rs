use super::app_state::AppState;
use super::capture::SystemSelection;
use super::hud;
use crate::core::flow::{FlowOutcome, SelectionSource, run_translation_flow};
use crate::core::press::CopyKey;
use crate::core::translate::Translation;
use block2::RcBlock;
use std::ptr::NonNull;
use tauri::{AppHandle, Manager};
use tauri_nspanel::objc2_app_kit::{NSEvent, NSEventMask, NSEventModifierFlags};

pub fn handle_hotkey(app: &AppHandle) {
    let already_running = {
        let state = app.state::<AppState>();
        state.diary.try_lock().is_err()
    };
    if already_running {
        return;
    }
    // Capture — main thread only: enigo/HIToolbox (TSM) require the main
    // queue; on a worker thread it is a guaranteed crash
    // (dispatch_assert_queue_fail).
    let (tx, rx) = std::sync::mpsc::channel();
    let _ = app.run_on_main_thread(move || {
        let _ = tx.send(SystemSelection.capture());
    });
    let captured = rx
        .recv_timeout(std::time::Duration::from_secs(2))
        .ok()
        .flatten();
    let Some(text) = captured else {
        return;
    };
    hud::show_hud_loading(app);
    let app_handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let state = app_handle.state::<AppState>();
        let diary = match state.diary.lock() {
            Ok(d) => d,
            Err(_) => return,
        };
        let provider = state.provider_snapshot();
        let outcome = tauri::async_runtime::block_on(run_translation_flow(
            &SystemSelection,
            Some(&text),
            &diary,
            &provider,
        ));
        match outcome {
            FlowOutcome::Ignored => {
                let _ = hud::hide_hud(&app_handle);
            }
            FlowOutcome::Translated(Translation {
                source,
                text,
                from_diary,
            }) => {
                let _ = hud::emit_result(
                    &app_handle,
                    hud::ResultPayload::success(&source, &text, from_diary),
                );
            }
            FlowOutcome::Failed(e, source) => {
                let _ = hud::emit_result(
                    &app_handle,
                    hud::ResultPayload::failure(&source, &e.to_string()),
                );
            }
        }
    });
}

/// Monotonic milliseconds since process start — for the double-press
/// recognizer; the core only consumes time (core/press.rs).
fn now_ms() -> u64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START
        .get_or_init(std::time::Instant::now)
        .elapsed()
        .as_millis() as u64
}

/// Hotkey "like Reverso Context": a double press of ⌘C or ⌃C within a
/// 500 ms window. Copy pairs are not disturbed: the NSEvent monitors listen
/// rather than intercept events; other apps' copy stays as it was.
///
/// keyDown without autorepeat repeats; the trigger is handle_hotkey.
fn key_of(event: &NSEvent) -> Option<CopyKey> {
    if event.isARepeat() || event.keyCode() != 8 {
        return None;
    }
    let flags = event.modifierFlags();
    let cmd = flags.contains(NSEventModifierFlags::Command);
    let ctrl = flags.contains(NSEventModifierFlags::Control);
    let other =
        flags.contains(NSEventModifierFlags::Option) || flags.contains(NSEventModifierFlags::Shift);
    match (cmd, ctrl, other) {
        (true, false, false) => Some(CopyKey::CmdC),
        (false, true, false) => Some(CopyKey::CtrlC),
        _ => None,
    }
}

fn on_key_down(app: &AppHandle, event: &NSEvent) {
    let Some(key) = key_of(event) else {
        return;
    };
    let doubled = {
        let state = app.state::<AppState>();
        state
            .press_guard
            .lock()
            .expect("press guard lock")
            .press(key, now_ms())
    };
    if doubled {
        handle_hotkey(app);
    }
}

/// Installs keyDown monitors (global and in own windows) on the main thread;
/// they live until the app exits.
pub fn install_double_press_trigger(app: &AppHandle) {
    let global_app = app.clone();
    let global_block = RcBlock::new(move |event: NonNull<NSEvent>| {
        // SAFETY: AppKit passes a valid NSEvent to the block for the duration of the call.
        on_key_down(&global_app, unsafe { event.as_ref() });
    });
    let local_app = app.clone();
    let local_block = RcBlock::new(move |event: NonNull<NSEvent>| -> *mut NSEvent {
        // SAFETY: AppKit passes a valid NSEvent to the block for the duration of the call.
        let event = unsafe { event.as_ref() };
        on_key_down(&local_app, event);
        std::ptr::from_ref(event).cast_mut()
    });
    // SAFETY: the mask and block types match what AppKit expects; the local
    // handler returns the passed event unchanged.
    unsafe {
        let global = NSEvent::addGlobalMonitorForEventsMatchingMask_handler(
            NSEventMask::KeyDown,
            &global_block,
        );
        let local = NSEvent::addLocalMonitorForEventsMatchingMask_handler(
            NSEventMask::KeyDown,
            &local_block,
        );
        std::mem::forget(global);
        std::mem::forget(local);
    }
    std::mem::forget(global_block);
    std::mem::forget(local_block);
}
