// SPDX-License-Identifier: LicenseRef-DirectEC-Proprietary
// Copyright (c) 2026 Spetnaz971. All rights reserved.
//! Input events and keyboard state.

/// Events from the Android side. Positions are in monitor coordinates, keys
/// and buttons use the codes of `linux/input-event-codes.h`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum InputEvent {
    PointerMotion {
        x: f64,
        y: f64,
    },
    /// Movement of a mouse, in its own units.
    PointerDelta {
        dx: f64,
        dy: f64,
    },
    PointerButton {
        button: u32,
        pressed: bool,
    },
    /// Positive values scroll right and down, in pixels.
    PointerScroll {
        dx: f64,
        dy: f64,
    },
    Key {
        code: u32,
        pressed: bool,
    },
    TouchDown {
        finger: i32,
        x: f64,
        y: f64,
    },
    TouchMotion {
        finger: i32,
        x: f64,
        y: f64,
    },
    TouchUp {
        finger: i32,
    },
}

/// Masks of the real modifiers, in the order fixed by X11 and kept by XKB.
const SHIFT: u32 = 1;
const LOCK: u32 = 1 << 1;
const CONTROL: u32 = 1 << 2;
const ALT: u32 = 1 << 3;
const NUM_LOCK: u32 = 1 << 4;
const SUPER: u32 = 1 << 6;
const ALT_GR: u32 = 1 << 7;

fn held_modifier(code: u32) -> Option<u32> {
    Some(match code {
        42 | 54 => SHIFT,
        29 | 97 => CONTROL,
        56 => ALT,
        100 => ALT_GR,
        125 | 126 => SUPER,
        _ => return None,
    })
}

fn locking_modifier(code: u32) -> Option<u32> {
    match code {
        58 => Some(LOCK),
        69 => Some(NUM_LOCK),
        _ => None,
    }
}

/// Keys held down and resulting modifiers.
#[derive(Debug, Clone, Default)]
pub struct Keyboard {
    pressed: Vec<u32>,
    locked: u32,
}

impl Keyboard {
    /// Returns `false` for a repeated press or an unknown release, which must
    /// not be forwarded: clients generate repetitions themselves.
    pub fn update(&mut self, code: u32, pressed: bool) -> bool {
        let known = self.pressed.iter().position(|&held| held == code);
        match (known, pressed) {
            (None, true) => {
                self.pressed.push(code);
                self.locked ^= locking_modifier(code).unwrap_or(0);
                true
            }
            (Some(index), false) => {
                self.pressed.remove(index);
                true
            }
            _ => false,
        }
    }

    pub fn pressed(&self) -> &[u32] {
        &self.pressed
    }

    /// `(depressed, locked)` masks of `wl_keyboard.modifiers`.
    pub fn modifiers(&self) -> (u32, u32) {
        let held = self
            .pressed
            .iter()
            .filter_map(|&code| held_modifier(code))
            .fold(0, |mask, modifier| mask | modifier);
        (held, self.locked)
    }
}

/// Keymap sent to clients. Its includes are resolved by libxkbcommon in the
/// data shipped with Wine, designated by `XKB_CONFIG_ROOT`.
///
/// `layout` is an XKB name such as `fr`, or `ch(fr)` for a variant; anything
/// unusual falls back to `us`.
pub fn keymap(layout: &str) -> String {
    let is_name = |name: &str| {
        (1..=16).contains(&name.len())
            && name
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
    };
    let is_safe = match layout.split_once('(') {
        Some((name, variant)) => is_name(name) && variant.strip_suffix(')').is_some_and(is_name),
        None => is_name(layout),
    };
    let layout = if is_safe { layout } else { "us" };
    format!(
        "xkb_keymap {{\n\
         xkb_keycodes {{ include \"evdev+aliases(qwerty)\" }};\n\
         xkb_types {{ include \"complete\" }};\n\
         xkb_compat {{ include \"complete\" }};\n\
         xkb_symbols {{ include \"pc+{layout}+inet(evdev)\" }};\n\
         }};\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_shift_keys_count_until_the_last_release() {
        let mut keyboard = Keyboard::default();
        assert!(keyboard.update(42, true));
        assert!(keyboard.update(54, true));
        assert!(keyboard.update(42, false));
        assert_eq!(keyboard.modifiers(), (SHIFT, 0));
        assert!(keyboard.update(54, false));
        assert_eq!(keyboard.modifiers(), (0, 0));
    }

    #[test]
    fn lock_keys_toggle_once_per_press() {
        let mut keyboard = Keyboard::default();
        assert!(keyboard.update(58, true));
        assert!(!keyboard.update(58, true));
        keyboard.update(58, false);
        assert_eq!(keyboard.modifiers(), (0, LOCK));
        keyboard.update(58, true);
        assert_eq!(keyboard.modifiers(), (0, 0));
    }

    #[test]
    fn unknown_releases_are_ignored() {
        let mut keyboard = Keyboard::default();
        assert!(!keyboard.update(30, false));
        keyboard.update(30, true);
        assert_eq!(keyboard.pressed(), [30]);
    }

    #[test]
    fn a_layout_cannot_inject_keymap_text() {
        assert!(keymap("fr").contains("\"pc+fr+inet(evdev)\""));
        assert!(keymap("ch(fr)").contains("\"pc+ch(fr)+inet(evdev)\""));
        for hostile in [
            "",
            "fr\" }; };",
            "../x",
            "a_very_long_layout_name",
            "ch()",
            "ch(fr",
            "ch(fr)+x",
        ] {
            assert!(keymap(hostile).contains("\"pc+us+inet(evdev)\""));
        }
    }
}
