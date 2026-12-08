//! System permissions (macOS) and prompting for them at startup. Both required
//! services are requested via the official APIs: for Accessibility — the
//! `AXIsProcessTrustedWithOptions(kAXTrustedCheckOptionPrompt: true)` dialog,
//! for Input Monitoring (the global keyDown monitors of the hotkey) —
//! `CGRequestListenEventAccess`. The dialogs are shown only if the permission
//! is not yet granted.

use core_foundation_sys::base::CFTypeRef;
use core_foundation_sys::dictionary::{
    CFDictionaryCreate, CFDictionaryRef, kCFCopyStringDictionaryKeyCallBacks,
    kCFTypeDictionaryValueCallBacks,
};
use core_foundation_sys::number::kCFBooleanTrue;
use std::ptr::null;

unsafe extern "C" {
    fn CGPreflightListenEventAccess() -> bool;
    fn CGRequestListenEventAccess() -> bool;
}

/// Is Input Monitoring granted? Silent check (no dialog).
fn preflight_listen_event_access() -> bool {
    unsafe { CGPreflightListenEventAccess() }
}

/// Is Accessibility granted? If not, the system shows the grant dialog; the
/// current trust state is returned.
fn ax_is_trusted_or_prompt() -> bool {
    unsafe {
        let options = ax_prompt_options();
        accessibility_sys::AXIsProcessTrustedWithOptions(options)
    }
}

/// The { kAXTrustedCheckOptionPrompt: true } dictionary for prompting with a
/// dialog. The key is the accessibility-sys exported constant: HIServices
/// looks up the value precisely by its pointer; a custom CFString with the
/// same text does not match and crashes AXIsProcessTrustedWithOptions
/// (CFGetTypeID(NULL)). The callbacks are canonical: the key is copied, the
/// value is retained as a CF type.
unsafe fn ax_prompt_options() -> CFDictionaryRef {
    unsafe {
        let keys: [*const CFTypeRef; 1] = [accessibility_sys::kAXTrustedCheckOptionPrompt.cast()];
        let values: [*const CFTypeRef; 1] = [kCFBooleanTrue.cast()];
        CFDictionaryCreate(
            null(),
            keys.as_ptr().cast(),
            values.as_ptr().cast(),
            1,
            &kCFCopyStringDictionaryKeyCallBacks,
            &kCFTypeDictionaryValueCallBacks,
        )
    }
}

/// Shows the system permission prompts only if the permission is not yet
/// granted. Call at startup on the main thread. Returns what was prompted —
/// for future UI messages.
pub fn prompt_missing_permissions() {
    // Accessibility: needed to capture the selection (AX/clipboard).
    if !ax_is_trusted_or_prompt() {
        eprintln!("leng: accessibility access not granted; prompt shown at startup");
    }
    // Input Monitoring: needed for the global keyDown monitors of the hotkey.
    if !preflight_listen_event_access() {
        let granted = unsafe { CGRequestListenEventAccess() };
        if !granted {
            eprintln!("leng: listen event access not granted; prompt shown at startup");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core_foundation_sys::dictionary::CFDictionaryGetValue;

    /// The system call is silent (no dialogs): the test asserts that the FFI
    /// is linked and returns a boolean. The dialog behavior itself is left to
    /// manual verification (docs/testing.md).
    #[test]
    fn preflight_links_and_reports() {
        let _ = preflight_listen_event_access();
    }

    /// Regression for SIGSEGV at startup: with the options dictionary using
    /// kCFCopyStringDictionaryKeyCallBacks, key comparison is by CFString
    /// value, and HIServices looks it up by the exported
    /// kAXTrustedCheckOptionPrompt. The key must be exactly this constant,
    /// otherwise the lookup yields NULL and HIServices crashes on
    /// CFGetTypeID(NULL).
    #[test]
    fn prompt_options_have_canonical_key_with_true_value() {
        unsafe {
            let options = ax_prompt_options();
            let value = core_foundation_sys::dictionary::CFDictionaryGetValue(
                options,
                accessibility_sys::kAXTrustedCheckOptionPrompt.cast(),
            );
            assert_eq!(
                value,
                core_foundation_sys::number::kCFBooleanTrue.cast::<std::ffi::c_void>()
            );
        }
    }
}
