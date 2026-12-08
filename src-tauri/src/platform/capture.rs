use super::clipboard_guard::capture_via_clipboard;
use crate::core::flow::SelectionSource;

/// Normalization of the captured fragment: trim whitespace, empty = absent.
pub fn normalize_capture(captured: Option<String>) -> Option<String> {
    captured
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty())
}

/// Main path: the AX API reads the selection from the focused element of the
/// active app. Requires Accessibility access (Privacy & Security).
fn capture_via_ax() -> Option<String> {
    use accessibility::{AXAttribute, AXUIElement};
    use core_foundation::string::CFString;

    let sys = AXUIElement::system_wide();
    let focused: AXUIElement = sys
        .attribute(&AXAttribute::new(&CFString::new("AXFocusedUIElement")))
        .ok()
        .and_then(|v| v.downcast_into::<AXUIElement>())?;
    focused
        .attribute(&AXAttribute::new(&CFString::new("AXSelectedText")))
        .ok()
        .and_then(|v| v.downcast_into::<CFString>())
        .map(|s| s.to_string())
}

pub struct SystemSelection;

impl SelectionSource for SystemSelection {
    fn capture(&self) -> Option<String> {
        capture_via_ax()
            .and_then(|t| normalize_capture(Some(t)))
            .or_else(capture_via_clipboard)
    }
}

/// Probing the AX access state — for diagnostics: None = permission not granted.
pub fn ax_available() -> bool {
    use accessibility::AXUIElement;
    AXUIElement::system_wide()
        .attribute(&accessibility::AXAttribute::new(
            &core_foundation::string::CFString::new("AXRole"),
        ))
        .is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_trims_and_drops_blank() {
        assert_eq!(
            normalize_capture(Some("  word \n".into())),
            Some("word".into())
        );
        assert_eq!(normalize_capture(Some("   ".into())), None);
        assert_eq!(normalize_capture(None), None);
    }
}
