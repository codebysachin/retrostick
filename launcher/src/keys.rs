//! Keyboard controls: which key presses which console button. Stored as a RetroArch
//! config fragment that run-game adds on top of the normal settings.
use std::{fs, io::{self, Write}, path::Path};

/// Label, RetroArch button, evdev code of the standard key.
pub const BUTTONS: [(&str, &str, u16); 16] = [
    ("D-pad up", "up", 103), ("D-pad down", "down", 108), ("D-pad left", "left", 105), ("D-pad right", "right", 106),
    ("A  (PlayStation Circle)", "a", 45), ("B  (PlayStation Cross)", "b", 44),
    ("X  (PlayStation Triangle)", "x", 31), ("Y  (PlayStation Square)", "y", 30),
    ("L", "l", 16), ("R", "r", 17), ("L2", "l2", 2), ("R2", "r2", 3), ("L3", "l3", 4), ("R3", "r3", 5),
    ("Select", "select", 54), ("Start", "start", 28),
];

/// Evdev code, RetroArch's name, what the menu shows. Esc and F1-F12 are left out on purpose:
/// they quit games and open the emulator settings.
const KEYS: &[(u16, &str, &str)] = &[
    (2, "num1", "1"), (3, "num2", "2"), (4, "num3", "3"), (5, "num4", "4"), (6, "num5", "5"),
    (7, "num6", "6"), (8, "num7", "7"), (9, "num8", "8"), (10, "num9", "9"), (11, "num0", "0"),
    (12, "minus", "-"), (13, "equals", "="), (14, "backspace", "Backspace"), (15, "tab", "Tab"),
    (16, "q", "Q"), (17, "w", "W"), (18, "e", "E"), (19, "r", "R"), (20, "t", "T"), (21, "y", "Y"),
    (22, "u", "U"), (23, "i", "I"), (24, "o", "O"), (25, "p", "P"), (26, "leftbracket", "["), (27, "rightbracket", "]"),
    (28, "enter", "Enter"), (29, "ctrl", "Left Ctrl"), (30, "a", "A"), (31, "s", "S"), (32, "d", "D"), (33, "f", "F"),
    (34, "g", "G"), (35, "h", "H"), (36, "j", "J"), (37, "k", "K"), (38, "l", "L"), (39, "semicolon", ";"),
    (40, "quote", "'"), (42, "shift", "Left Shift"), (43, "backslash", "\\"), (44, "z", "Z"), (45, "x", "X"),
    (46, "c", "C"), (47, "v", "V"), (48, "b", "B"), (49, "n", "N"), (50, "m", "M"), (51, "comma", ","),
    (52, "period", "."), (53, "slash", "/"), (54, "rshift", "Right Shift"), (55, "multiply", "Keypad *"),
    (56, "alt", "Left Alt"), (57, "space", "Space"), (71, "keypad7", "Keypad 7"), (72, "keypad8", "Keypad 8"),
    (73, "keypad9", "Keypad 9"), (74, "subtract", "Keypad -"), (75, "keypad4", "Keypad 4"), (76, "keypad5", "Keypad 5"),
    (77, "keypad6", "Keypad 6"), (78, "add", "Keypad +"), (79, "keypad1", "Keypad 1"), (80, "keypad2", "Keypad 2"),
    (81, "keypad3", "Keypad 3"), (82, "keypad0", "Keypad 0"), (96, "kp_enter", "Keypad Enter"), (97, "rctrl", "Right Ctrl"),
    (100, "ralt", "Right Alt"), (102, "home", "Home"), (103, "up", "Up arrow"), (104, "pageup", "Page Up"),
    (105, "left", "Left arrow"), (106, "right", "Right arrow"), (107, "end", "End"), (108, "down", "Down arrow"),
    (109, "pagedown", "Page Down"), (110, "insert", "Insert"), (111, "del", "Delete"),
];

/// Emulator shortcuts on ordinary keys. Switched off so that a chosen key cannot also reset or pause the game.
const SHORTCUTS: &[&str] = &[
    "cheat_index_minus", "cheat_index_plus", "cheat_toggle", "frame_advance",
    "hold_fast_forward", "hold_slowmotion", "netplay_game_watch", "netplay_player_chat",
    "pause_toggle", "reset", "rewind", "shader_next",
    "shader_prev", "shader_toggle", "toggle_fast_forward", "toggle_fullscreen",
    "volume_down", "volume_up",
];

#[derive(Clone, Debug, PartialEq)]
pub struct Keys([u16; BUTTONS.len()]);

impl Default for Keys { fn default() -> Self { Keys(BUTTONS.map(|b| b.2)) } }

impl Keys {
    pub fn usable(code: u16) -> bool { KEYS.iter().any(|k| k.0 == code) }
    pub fn label(&self, button: usize) -> &'static str { KEYS.iter().find(|k| k.0 == self.0[button]).map_or("?", |k| k.2) }
    /// Gives `button` a new key. A key in use elsewhere is swapped, so no button loses its key.
    pub fn set(&mut self, button: usize, code: u16) {
        if !Self::usable(code) { return; }
        if let Some(other) = self.0.iter().position(|c| *c == code) { self.0[other] = self.0[button]; }
        self.0[button] = code;
    }
    pub fn to_cfg(&self) -> String {
        let mut s = String::from("# Written by the Controls screen of the RetroStick menu.\n");
        for (b, code) in BUTTONS.iter().zip(self.0) {
            let name = KEYS.iter().find(|k| k.0 == code).map_or("nul", |k| k.1);
            s += &format!("input_player1_{} = \"{name}\"\n", b.1);
        }
        for h in SHORTCUTS { s += &format!("input_{h} = \"nul\"\n"); }
        s
    }
    /// Reads a saved file. A damaged file, or one that gives a key to two buttons, means the standard keys.
    pub fn from_cfg(text: &str) -> Keys {
        let mut k = Keys::default();
        for (i, b) in BUTTONS.iter().enumerate() {
            let want = format!("input_player1_{}", b.1);
            let name = text.lines().filter_map(|l| l.split_once('=')).find(|(n, _)| n.trim() == want).map(|(_, v)| v.trim().trim_matches('"'));
            match name.and_then(|n| KEYS.iter().find(|k| k.1 == n)) { Some(key) => k.0[i] = key.0, None => return Keys::default() }
        }
        let mut seen = k.0; seen.sort_unstable();
        if seen.windows(2).any(|w| w[0] == w[1]) { Keys::default() } else { k }
    }
    pub fn load(path: &Path) -> Keys { fs::read_to_string(path).map_or_else(|_| Keys::default(), |t| Keys::from_cfg(&t)) }
    /// Writes beside the old file first, so a power cut cannot leave half a file.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        let tmp = path.with_extension("new");
        let mut f = fs::File::create(&tmp)?;
        f.write_all(self.to_cfg().as_bytes())?;
        f.sync_all()?;
        fs::rename(&tmp, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn saves_and_loads() {
        let mut k = Keys::default();
        k.set(4, 37); // A button on the K key
        assert!(k.to_cfg().contains("input_player1_a = \"k\""));
        assert_eq!(Keys::from_cfg(&k.to_cfg()), k);
        let p = std::env::temp_dir().join(format!("rs-keys-{}.cfg", std::process::id()));
        k.save(&p).unwrap(); k.save(&p).unwrap(); // replacing works too
        assert_eq!(Keys::load(&p), k);
    }
    #[test]
    fn used_keys_are_swapped() {
        let mut k = Keys::default();
        k.set(4, 44); // A takes Z, which B had
        assert_eq!((k.label(4), k.label(5)), ("Z", "X"));
    }
    #[test]
    fn reserved_and_unknown_keys_are_refused() {
        let mut k = Keys::default();
        for code in [1, 59, 88, 0x130, 999] { k.set(0, code); }
        assert_eq!(k, Keys::default());
    }
    #[test]
    fn damaged_files_fall_back() {
        assert_eq!(Keys::from_cfg(""), Keys::default());
        assert_eq!(Keys::from_cfg(&Keys::default().to_cfg().replace("\"z\"", "\"x\"")), Keys::default());
        assert_eq!(Keys::load(Path::new("/nope")), Keys::default());
    }
    #[test]
    fn tables_have_no_duplicates() {
        for (i, a) in KEYS.iter().enumerate() { for b in &KEYS[i + 1..] { assert!(a.0 != b.0 && a.1 != b.1 && a.2 != b.2); } }
        assert!(BUTTONS.iter().all(|b| Keys::usable(b.2)));
    }
}
