use arboard::Clipboard;
use enigo::Keyboard;
use std::time::{Duration, Instant};

/// Clipboard snapshot for the duration of capture: arm() saves the current
/// text, Drop restores it on any exit (including an early `?`) — the user
/// does not lose what they copied themselves.
pub struct ClipboardGuard {
    clipboard: Clipboard,
    original: Option<String>,
}

impl ClipboardGuard {
    pub fn arm() -> Option<Self> {
        let mut clipboard = Clipboard::new().ok()?;
        let original = clipboard.get_text().ok();
        Some(Self {
            clipboard,
            original,
        })
    }
}

impl Drop for ClipboardGuard {
    fn drop(&mut self) {
        if let Some(original) = &self.original {
            let _ = self.clipboard.set_text(original.clone());
        }
    }
}

/// Pure logic for accepting copied text: the text matches the snapshot made
/// before Cmd+C — the clipboard did not change, there was no selection → None.
pub fn accept_copied_text(copied: Option<String>, snapshot: Option<String>) -> Option<String> {
    copied.filter(|t| !t.trim().is_empty() && Some(t) != snapshot.as_ref())
}

/// Fallback capture: emulate Cmd+C and wait for text to appear in the clipboard.
pub fn capture_via_clipboard() -> Option<String> {
    let mut guard = ClipboardGuard::arm()?;
    let mut enigo = enigo::Enigo::new(&enigo::Settings::default()).ok()?;
    let _ = enigo.key(enigo::Key::Meta, enigo::Direction::Press);
    let _ = enigo.key(enigo::Key::Unicode('c'), enigo::Direction::Click);
    let _ = enigo.key(enigo::Key::Meta, enigo::Direction::Release);

    let deadline = Instant::now() + Duration::from_millis(500);
    let mut text: Option<String> = None;
    while Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(25));
        text = guard
            .clipboard
            .get_text()
            .ok()
            .filter(|t| !t.trim().is_empty());
        if text.is_some() {
            break;
        }
    }
    text.map(|t| t.trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::accept_copied_text;

    #[test]
    fn unchanged_clipboard_is_rejected() {
        assert_eq!(
            accept_copied_text(Some("stale".into()), Some("stale".into())),
            None
        );
    }

    #[test]
    fn changed_clipboard_is_accepted() {
        assert_eq!(
            accept_copied_text(Some("fresh".into()), Some("stale".into())),
            Some("fresh".into())
        );
    }

    #[test]
    fn empty_snapshot_accepts_any_text() {
        // before Cmd+C the clipboard held no text (or held an image) — any
        // non-empty text after copying is accepted.
        assert_eq!(
            accept_copied_text(Some("fresh".into()), None),
            Some("fresh".into())
        );
    }
}
