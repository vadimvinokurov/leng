/// Recognizer of the double press of the "copy" key (⌘C / ⌃C): a repeat
/// press of the same key within the time window counts as a double press.
/// Time moments arrive from the outside in milliseconds — the core stays
/// clean and testable without clocks; the trigger resets the pair (a new
/// one is required).

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CopyKey {
    CmdC,
    CtrlC,
}

pub const DOUBLE_PRESS_WINDOW_MS: u64 = 500;

pub struct DoublePressGuard {
    window_ms: u64,
    last: Option<(CopyKey, u64)>,
}

impl DoublePressGuard {
    pub fn new(window_ms: u64) -> Self {
        Self {
            window_ms,
            last: None,
        }
    }

    /// true — the press completes a double press (same key, within the window).
    pub fn press(&mut self, key: CopyKey, at_ms: u64) -> bool {
        let done = matches!(&self.last, Some((k, t)) if *k == key && at_ms >= *t && at_ms - *t <= self.window_ms);
        self.last = None;
        if !done {
            self.last = Some((key, at_ms));
        }
        done
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_press_is_not_double() {
        let mut g = DoublePressGuard::new(500);
        assert!(!g.press(CopyKey::CmdC, 100));
    }

    #[test]
    fn second_press_within_window_triggers() {
        let mut g = DoublePressGuard::new(500);
        assert!(!g.press(CopyKey::CmdC, 100));
        assert!(g.press(CopyKey::CmdC, 220));
    }

    #[test]
    fn second_press_at_window_edge_triggers() {
        // 500 ms is exactly the window edge, counted as a "double press".
        let mut g = DoublePressGuard::new(500);
        assert!(!g.press(CopyKey::CmdC, 0));
        assert!(g.press(CopyKey::CmdC, 500));
    }

    #[test]
    fn gap_beyond_window_resets_the_pair() {
        let mut g = DoublePressGuard::new(500);
        assert!(!g.press(CopyKey::CmdC, 0));
        assert!(!g.press(CopyKey::CmdC, 501));
        // After the gap the pair can become double again: the first press
        // starts it, the second completes it.
        assert!(!g.press(CopyKey::CtrlC, 540));
        assert!(g.press(CopyKey::CtrlC, 600));
    }

    #[test]
    fn different_key_does_not_trigger() {
        let mut g = DoublePressGuard::new(500);
        assert!(!g.press(CopyKey::CmdC, 100));
        assert!(!g.press(CopyKey::CtrlC, 150));
        // The last one recorded is ⌃C: an immediate repeated ⌘C is not a double press.
        assert!(!g.press(CopyKey::CmdC, 200));
    }

    #[test]
    fn after_trigger_the_guard_starts_fresh() {
        // After a triggered double the trigger requires a new pair: an
        // immediate third press does not fire again.
        let mut g = DoublePressGuard::new(500);
        assert!(!g.press(CopyKey::CmdC, 100));
        assert!(g.press(CopyKey::CmdC, 200));
        assert!(!g.press(CopyKey::CmdC, 260));
        assert!(g.press(CopyKey::CmdC, 300));
    }
}
