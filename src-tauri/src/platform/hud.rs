use std::ptr::NonNull;

use block2::RcBlock;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl};
use tauri_nspanel::{CollectionBehavior, ManagerExt, PanelBuilder, PanelLevel, StyleMask, tauri_panel};
// NOTE: the tauri_panel! macro imports NSEvent/NSPoint/NSRect/NSSize into
// this module itself; objc2-app-kit is qualified with an alias to avoid clashing.
use tauri_nspanel::objc2_app_kit as appkit;

tauri_panel! {
    panel!(HudPanel {
        config: {
            can_become_key_window: false,
            can_become_main_window: false,
            is_floating_panel: true
        }
    })
}

pub const HUD_LABEL: &str = "hud";

#[derive(Debug, serde::Serialize)]
pub struct ResultPayload {
    pub source: String,
    pub translation: String,
    pub from_diary: bool,
    pub ok: bool,
    pub message: Option<String>,
}

impl ResultPayload {
    pub fn success(source: &str, translation: &str, from_diary: bool) -> Self {
        Self {
            source: source.into(),
            translation: translation.into(),
            from_diary,
            ok: true,
            message: None,
        }
    }

    pub fn failure(source: &str, message: &str) -> Self {
        Self {
            source: source.into(),
            translation: String::new(),
            from_diary: false,
            ok: false,
            message: Some(message.into()),
        }
    }
}

/// Panel overlay configuration from the canonical recipe for panels that
/// must show over other apps' fullscreen Spaces (tauri#5566, EcoPaste#728):
/// level Status (25, MainMenu+1) — Floating is unstable over fullscreen
/// Spaces on recent macOS; nonactivating style mask — tauri-nspanel 2.1.1
/// syncs it with WindowServer via _setPreventsActivation (tauri-nspanel#139),
/// otherwise showing the panel or clicking it activates leng and macOS
/// switches the Space to the desktop; canJoinAllSpaces + stationary +
/// fullScreenAuxiliary — the panel joins every Space, including fullscreen
/// ones, and stays put; ignoresCycle keeps it out of the window cycle.
pub fn setup_hud_panel(app: &AppHandle) -> tauri::Result<()> {
    let (x, y) = top_center_position(app)?;
    // The window is made untitled and transparent BEFORE the webview is
    // created: changing the style mask after WKWebView installs observers
    // crashes AppKit.
    let panel = PanelBuilder::<_, HudPanel>::new(app, HUD_LABEL)
        .url(WebviewUrl::App("index.html#/hud".into()))
        .title("HUD")
        .size(tauri::Size::Logical(tauri::LogicalSize::new(
            HUD_MIN_WIDTH_LOGICAL,
            HUD_MIN_WINDOW_H,
        )))
        .position(tauri::Position::Logical(tauri::LogicalPosition::new(x, y)))
        .with_window(|builder| builder.decorations(false).transparent(true).visible(false))
        .becomes_key_only_if_needed(true)
        .add_style_mask(StyleMask::empty().nonactivating_panel())
        .level(PanelLevel::Status)
        .collection_behavior(
            CollectionBehavior::new()
                .can_join_all_spaces()
                .stationary()
                .full_screen_auxiliary()
                .ignores_cycle(),
        )
        // The card's shadow is CSS (0 12px 40px); the AppKit system shadow on
        // a transparent window draws banding artifacts along the edges.
        .has_shadow(false)
        .build()?;
    install_outside_click_dismiss(app);
    let _ = panel;
    Ok(())
}

fn top_center_position(app: &AppHandle) -> tauri::Result<(f64, f64)> {
    let monitor = app
        .primary_monitor()?
        .ok_or_else(|| tauri::Error::WindowNotFound)?;
    let scale = monitor.scale_factor();
    let width = HUD_MAX_WIDTH_LOGICAL;
    let logical_width = monitor.size().width as f64 / scale;
    let x = (logical_width - width) / 2.0;
    Ok((x, 40.0))
}

/// AppKit window operations (orderWindow) — main thread only: from an async
/// command that is a guaranteed SIGTRAP (`dispatch_assert_queue_fail`). Every
/// show/hide call is forced through run_on_main_thread with the result awaited.
fn panel_op_on_main<F>(app: &AppHandle, f: F) -> tauri::Result<()>
where
    F: FnOnce(&tauri_nspanel::PanelHandle<tauri::Wry>) + Send + 'static,
{
    let app = app.clone();
    let inner = app.clone();
    let (tx, rx) = std::sync::mpsc::channel();
    let run = inner.run_on_main_thread(move || {
        let res = app
            .get_webview_panel(HUD_LABEL)
            .map_err(|_| tauri::Error::WindowNotFound)
            .map(|p| f(&p));
        if let Err(res) = tx.send(res) {
            eprintln!("hud panel op result send failed: {res:?}");
        }
    });
    let _ = run;
    rx.recv_timeout(std::time::Duration::from_secs(2))
        .map_err(|_| tauri::Error::WindowNotFound)?
}

pub fn hide_hud(app: &AppHandle) -> tauri::Result<()> {
    panel_op_on_main(app, |panel| panel.hide())
}

/// Window limits (including the transparent 24px margin around the card for
/// the shadow): visual column 224–360 × [100, 242], +48 per side.
const HUD_MIN_WIDTH_LOGICAL: f64 = 272.0;
const HUD_MAX_WIDTH_LOGICAL: f64 = 408.0;
const HUD_MIN_WINDOW_H: f64 = 148.0;
const HUD_MAX_WINDOW_H: f64 = 290.0;

/// The HUD window is clamped to the design bounds; the
/// sizes come from the webview — the card plus the margin. Between the
/// minimum and the maximum — by content.
fn hud_window_size(width: f64, height: f64) -> (f64, f64) {
    (
        width.clamp(HUD_MIN_WIDTH_LOGICAL, HUD_MAX_WIDTH_LOGICAL),
        height.clamp(HUD_MIN_WINDOW_H, HUD_MAX_WINDOW_H),
    )
}

/// Window position in logical coordinates (top-left origin): like a context
/// menu — the top-left corner slightly below-right of the cursor, clamped
/// into the monitor with the cursor. mouse and monitor are physical pixels.
fn position_near_cursor(
    mouse: (f64, f64),
    size: (f64, f64),
    monitor_origin: (f64, f64),
    monitor_size: (f64, f64),
    scale: f64,
) -> (f64, f64) {
    let margin = 12.0;
    let offset = 8.0; // like a menu: the panel starts slightly below the cursor
    // Cursor logical coordinates (local to the monitor).
    let mx = (mouse.0 - monitor_origin.0) / scale;
    let my = (mouse.1 - monitor_origin.1) / scale;
    let mon_w = monitor_size.0 / scale;
    let mon_h = monitor_size.1 / scale;
    let x = (mx + offset).min(mon_w - size.0 - margin).max(margin);
    let y = (my + offset).min(mon_h - size.1 - margin).max(margin);
    (monitor_origin.0 / scale + x, monitor_origin.1 / scale + y)
}

/// The monitor containing the cursor; the top-left corner of the HUD window
/// is positioned next to it. Requires the main thread (AppKit mouse location).
fn cursor_anchor(app: &AppHandle) -> tauri::Result<(f64, f64)> {
    let mouse = app.cursor_position()?;
    let monitor = app
        .available_monitors()?
        .into_iter()
        .find(|m| {
            let (mx, my) = (m.position().x as f64, m.position().y as f64);
            let (mw, mh) = (m.size().width as f64, m.size().height as f64);
            mouse.x >= mx && mouse.x < mx + mw && mouse.y >= my && mouse.y < my + mh
        })
        .or_else(|| app.primary_monitor().ok().flatten())
        .ok_or(tauri::Error::WindowNotFound)?;
    Ok(position_near_cursor(
        (mouse.x, mouse.y),
        (HUD_MAX_WIDTH_LOGICAL, HUD_MAX_WINDOW_H),
        (monitor.position().x as f64, monitor.position().y as f64),
        (monitor.size().width as f64, monitor.size().height as f64),
        monitor.scale_factor(),
    ))
}

/// HUD window position on the main thread with the result awaited. IMPORTANT:
/// the window is fetched via get_webview_window, not PanelHandle::to_window()
/// — the latter is destructive: it deregisters the panel (remove_webview_panel)
/// and returns the window to its original class, after which get_webview_panel
/// fails forever (PanelNotFound) and dismissing on outside click dies.
fn position_hud_window(app: &AppHandle, x: f64, y: f64) -> tauri::Result<()> {
    let app = app.clone();
    let inner = app.clone();
    let (tx, rx) = std::sync::mpsc::channel();
    let _ = inner.run_on_main_thread(move || {
        let res = app
            .get_webview_window(HUD_LABEL)
            .ok_or(tauri::Error::WindowNotFound)
            .and_then(|window| {
                window.set_position(tauri::Position::Logical(tauri::LogicalPosition::new(x, y)))
            });
        if let Err(res) = tx.send(res) {
            eprintln!("hud position result send failed: {res:?}");
        }
    });
    rx.recv_timeout(std::time::Duration::from_secs(2))
        .map_err(|_| tauri::Error::WindowNotFound)?
}

/// Shows the HUD at the cursor, in the style of a context menu.
pub fn show_hud_at_cursor(app: &AppHandle) -> tauri::Result<()> {
    let (x, y) = cursor_anchor(app)?;
    // Positioning happens before orderFront to avoid a jump.
    position_hud_window(app, x, y)?;
    panel_op_on_main(app, |panel| panel.show())
}

/// Fit the window to the content: the webview measures the card and calls this.
/// Sizes are clamped to the design bounds (width [224, 360], height [100, 240]).
pub fn resize_hud(app: &AppHandle, width: f64, height: f64) -> tauri::Result<()> {
    let (width, height) = hud_window_size(width, height);
    panel_op_on_main(app, move |panel| {
        panel.set_content_size(width, height);
    })
}

pub fn emit_result(app: &AppHandle, payload: ResultPayload) -> tauri::Result<()> {
    app.emit("hud://result", serde_json::to_value(payload)?)?;
    Ok(())
}

pub fn emit_clear(app: &AppHandle) -> tauri::Result<()> {
    app.emit("hud://clear", ())?;
    Ok(())
}

/// A point (screen coordinates, bottom-left origin) outside the panel frame.
fn point_outside_frame(point: NSPoint, frame: NSRect) -> bool {
    let max = frame.max();
    point.x < frame.origin.x || point.x > max.x || point.y < frame.origin.y || point.y > max.y
}

const DISMISS_MOUSE_MASK: appkit::NSEventMask = appkit::NSEventMask::LeftMouseDown
    .union(appkit::NSEventMask::RightMouseDown)
    .union(appkit::NSEventMask::OtherMouseDown);

/// Clicks outside the visible panel frame dismiss it. The panel is
/// non-activating and never becomes the key window, so there are no resign
/// notifications: the only way is to catch mouseDown globally (other apps)
/// and locally (own windows and the tray).
fn hide_panel_if_mouse_outside(app: &AppHandle, _event: &NSEvent) {
    let Ok(panel) = app.get_webview_panel(HUD_LABEL) else {
        return;
    };
    if !panel.is_visible() {
        return;
    }
    let frame = panel.as_panel().frame();
    let mouse = NSEvent::mouseLocation();
    if point_outside_frame(mouse, frame) {
        // Monitor handlers run on the main thread where the monitor was
        // created, so AppKit orderOut is safe here.
        panel.hide();
    }
}

/// Installs mouseDown monitors on the main thread; they live until the app exits.
fn install_outside_click_dismiss(app: &AppHandle) {
    let global_app = app.clone();
    let global_block = RcBlock::new(move |event: NonNull<NSEvent>| {
        // SAFETY: AppKit passes a valid NSEvent to the block for the duration of the call.
        hide_panel_if_mouse_outside(&global_app, unsafe { event.as_ref() });
    });
    let local_app = app.clone();
    let local_block = RcBlock::new(move |event: NonNull<NSEvent>| -> *mut NSEvent {
        // SAFETY: AppKit passes a valid NSEvent to the block for the duration of the call.
        let event = unsafe { event.as_ref() };
        hide_panel_if_mouse_outside(&local_app, event);
        std::ptr::from_ref(event).cast_mut()
    });
    // SAFETY: the mask and block types match what AppKit expects; the local
    // handler returns the passed event unchanged.
    unsafe {
        let global = NSEvent::addGlobalMonitorForEventsMatchingMask_handler(
            DISMISS_MOUSE_MASK,
            &global_block,
        );
        let local =
            NSEvent::addLocalMonitorForEventsMatchingMask_handler(DISMISS_MOUSE_MASK, &local_block);
        std::mem::forget(global);
        std::mem::forget(local);
    }
    std::mem::forget(global_block);
    std::mem::forget(local_block);
}

pub fn show_hud_loading(app: &AppHandle) {
    let _ = show_hud_at_cursor(app);
    let _ = emit_clear(app);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(x: f64, y: f64, w: f64, h: f64) -> NSRect {
        NSRect::new(NSPoint::new(x, y), NSSize::new(w, h))
    }

    const SIZE: (f64, f64) = (480.0, 240.0);
    const MON: (f64, f64) = (0.0, 0.0);

    #[test]
    fn outside_frame_dismisses_inside_frame_does_not() {
        let frame = frame(100.0, 100.0, 480.0, 240.0);

        // To the left and below the panel — outside.
        assert!(point_outside_frame(NSPoint::new(50.0, 200.0), frame));
        assert!(point_outside_frame(NSPoint::new(300.0, 50.0), frame));
        // To the right and above the panel — outside.
        assert!(point_outside_frame(NSPoint::new(600.0, 200.0), frame));
        assert!(point_outside_frame(NSPoint::new(300.0, 400.0), frame));
        // Corners and center of the frame — inside.
        assert!(!point_outside_frame(NSPoint::new(100.0, 100.0), frame));
        assert!(!point_outside_frame(NSPoint::new(580.0, 340.0), frame));
        assert!(!point_outside_frame(NSPoint::new(340.0, 220.0), frame));
    }

    #[test]
    fn cursor_anchor_sits_below_right_of_cursor() {
        let (x, y) = position_near_cursor((600.0, 300.0), SIZE, MON, (2000.0, 1200.0), 1.0);
        assert!(x > 600.0 && y > 300.0);
        // Fully on screen.
        assert!(x + SIZE.0 <= 2000.0 && y + SIZE.1 <= 1200.0);
    }

    #[test]
    fn cursor_anchor_clamps_to_monitor_edges() {
        // Cursor at the bottom-right edge: the panel does not overflow, the margin is visible.
        let (x, y) = position_near_cursor((1990.0, 1190.0), SIZE, MON, (2000.0, 1200.0), 1.0);
        assert!(x + SIZE.0 <= 2000.0);
        assert!(y + SIZE.1 <= 1200.0);
        assert!(x > 1000.0 && y > 500.0, "прижата к краю, а не к центру");

        // Cursor at the top-left edge: it does not go negative.
        let (x, y) = position_near_cursor((0.0, 0.0), SIZE, MON, (2000.0, 1200.0), 1.0);
        assert!(x >= 0.0 && y >= 0.0);
    }

    #[test]
    fn hud_window_size_is_clamped_to_design_bounds() {
        // Width: narrow clamps to the minimum, wide to the maximum, in between — as is.
        let (w, _h) = hud_window_size(100.0, 180.0);
        assert_eq!(w, HUD_MIN_WIDTH_LOGICAL);
        let (w, _h) = hud_window_size(520.0, 180.0);
        assert_eq!(w, HUD_MAX_WIDTH_LOGICAL);
        let (w, _h) = hud_window_size(300.0, 180.0);
        assert_eq!(w, 300.0);
        // Height: minimum and maximum clamp, the middle is preserved.
        let (_w, h) = hud_window_size(300.0, 40.0);
        assert_eq!(h, HUD_MIN_WINDOW_H);
        let (_w, h) = hud_window_size(300.0, 500.0);
        assert_eq!(h, HUD_MAX_WINDOW_H);
        let (_w, h) = hud_window_size(300.0, 180.5);
        assert_eq!(h, 180.5);
    }

    #[test]
    fn cursor_anchor_scales_and_offsets_monitor_origin() {
        // Monitor to the right and 2x: coordinates are converted to logical.
        let (x, _y) =
            position_near_cursor((6000.0, 300.0), SIZE, (5120.0, 0.0), (2560.0, 1440.0), 2.0);
        assert!(
            x > 2560.0,
            "окно в логических координатах второго монитора ({x})"
        );
        assert!(x + SIZE.0 <= 5120.0 + 1280.0);
    }
}
