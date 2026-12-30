// ────────────────────────────────────────────────────────────
//   Tools Support
//   Design and development, from first sketch to release:
//   Bielov Solutions · https://www.bielovsolutions.com
// ────────────────────────────────────────────────────────────

//! Keyboard events and output actions exchanged with the platform layer.

/// What the user did, already translated from raw key codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputEvent {
    Char(char),
    Backspace,
    /// Enter, Esc, arrows, mouse click, window switch: the current word is over.
    Reset,
}

/// One step of typing a trigger's response.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Text(String),
    Key(Key),
    DelayMs(u64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Backspace,
    Enter,
    /// Shift+Enter.
    NewLine,
    Left,
    /// Function key, 1..=12.
    F(u8),
}

/// Whether a key down is Windows repeating a held key. The release can be lost
/// (the hook misses keys typed into a program run as administrator), so an old
/// press does not count: a held key repeats within a second. Times are in ms.
pub fn is_repeat(previous: Option<u32>, now: u32) -> bool {
    const LONGEST_REPEAT_DELAY: u32 = 1100;
    previous.is_some_and(|then| now.wrapping_sub(then) <= LONGEST_REPEAT_DELAY)
}

/// Command lines and places that run what is typed into them (the Run box and
/// Start search among them): an answer ending in {Enter}, say from a shared
/// trigger file, would execute there.
const UNSAFE_TARGETS: [&str; 30] = [
    "cmd.exe",
    "powershell.exe",
    "powershell_ise.exe",
    "pwsh.exe",
    "windowsterminal.exe",
    "conhost.exe",
    "openconsole.exe",
    "wt.exe",
    "wsl.exe",
    "bash.exe",
    "mintty.exe",
    "alacritty.exe",
    "wezterm-gui.exe",
    "putty.exe",
    "explorer.exe",
    "searchhost.exe",
    "searchapp.exe",
    "startmenuexperiencehost.exe",
    "regedit.exe",
    "taskmgr.exe",
    "conemu.exe",
    "conemu64.exe",
    "hyper.exe",
    "tabby.exe",
    "warp.exe",
    "kitty.exe",
    "ubuntu.exe",
    "far.exe",
    "totalcmd.exe",
    "totalcmd64.exe",
];

/// `process` is a lower-case file name.
pub fn is_unsafe_target(process: &str) -> bool {
    UNSAFE_TARGETS.contains(&process)
}

#[cfg(test)]
mod tests {
    use super::is_repeat;

    #[test]
    fn a_lost_release_does_not_swallow_the_next_press() {
        assert!(!is_repeat(None, 5000));
        assert!(is_repeat(Some(5000), 5500));
        assert!(!is_repeat(Some(5000), 7000));
        // The event clock wraps around after 49 days.
        assert!(is_repeat(Some(u32::MAX - 10), 20));
    }
}
