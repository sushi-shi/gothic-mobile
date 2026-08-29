//! Map a `winit` physical key to the raw Nokia `FullCanvas` code the transliterated
//! `keyPressed(int)` expects. The device queue rejects anything outside the game's
//! vocabulary (R10), so an unmapped key simply produces `None` and is dropped.
//!
//! Two overlapping schemes are offered, both mapping to the SAME Nokia codes the
//! phone sent — so the game is driven identically either way (the mobile cluster is
//! host ergonomics, not a behavioural change):
//!
//! | keyboard                              | Nokia key        | code |
//! |---------------------------------------|------------------|------|
//! | Arrow Up / Down / Left / Right        | D-pad            | -1..-4 |
//! | **W / S / A / D**                     | D-pad (move)     | -1/-2/-3/-4 |
//! | Enter, Space, Numpad Enter, Numpad 5  | Fire / select    | -5   |
//! | **X**                                 | Fire / select    | -5   |
//! | F1                                    | left soft key    | -6   |
//! | **Q**                                 | left soft key    | -6   |
//! | F2                                    | right soft key   | -7   |
//! | **E**                                 | right soft key   | -7   |
//! | **R**                                 | star `*`         | 42   |
//! | **F**                                 | pound `#`        | 35   |
//! | 0–9 (top row or numpad)               | number keys      | 48–57 |
//! | Numpad `*`  / `[`                      | star `*`         | 42   |
//! | `]` / `\`                             | pound `#`        | 35   |
//!
//! The mobile (WASD + Q/E/X/F/R) cluster mirrors stalker-mobile's keymap so the two
//! ports feel the same under one left hand: W/A/S/D move, Q/E are the soft keys, X
//! fires/confirms, and R/F reach the phone's `*`/`#` (the quickslot / action keys).
//! It is purely additive — every original binding still works.
//!
//! (Escape is handled by the window shell as "quit", not routed to the game.)

use gothic_me::canvas::{
    KEY_DOWN, KEY_FIRE, KEY_LEFT, KEY_RIGHT, KEY_SOFTKEY1, KEY_SOFTKEY2, KEY_UP,
};
use winit::keyboard::KeyCode;

/// The raw Nokia code for a physical key, or `None` if the game has no use for it.
pub fn nokia_code(key: KeyCode) -> Option<i32> {
    Some(match key {
        // D-pad: arrows, plus the mobile-friendly WASD cluster (same codes).
        KeyCode::ArrowUp | KeyCode::KeyW => KEY_UP,
        KeyCode::ArrowDown | KeyCode::KeyS => KEY_DOWN,
        KeyCode::ArrowLeft | KeyCode::KeyA => KEY_LEFT,
        KeyCode::ArrowRight | KeyCode::KeyD => KEY_RIGHT,

        // Fire / select: Enter/Space/Numpad, plus X (a left-hand fire key).
        KeyCode::Enter
        | KeyCode::NumpadEnter
        | KeyCode::Space
        | KeyCode::Numpad5
        | KeyCode::KeyX => KEY_FIRE,

        // Soft keys: F1/F2, plus Q/E (flanking WASD, like stalker's Q/E).
        KeyCode::F1 | KeyCode::KeyQ => KEY_SOFTKEY1,
        KeyCode::F2 | KeyCode::KeyE => KEY_SOFTKEY2,

        KeyCode::Digit0 | KeyCode::Numpad0 => b'0' as i32,
        KeyCode::Digit1 | KeyCode::Numpad1 => b'1' as i32,
        KeyCode::Digit2 | KeyCode::Numpad2 => b'2' as i32,
        KeyCode::Digit3 | KeyCode::Numpad3 => b'3' as i32,
        KeyCode::Digit4 | KeyCode::Numpad4 => b'4' as i32,
        // Numpad5 is Fire above; the top-row 5 remains a digit.
        KeyCode::Digit5 => b'5' as i32,
        KeyCode::Digit6 | KeyCode::Numpad6 => b'6' as i32,
        KeyCode::Digit7 | KeyCode::Numpad7 => b'7' as i32,
        KeyCode::Digit8 | KeyCode::Numpad8 => b'8' as i32,
        KeyCode::Digit9 | KeyCode::Numpad9 => b'9' as i32,

        // Star `*` and pound `#`: the phone symbol keys (the quickslot / action
        // keys). Reachable as R and F for the mobile cluster, plus punctuation.
        KeyCode::NumpadMultiply | KeyCode::BracketLeft | KeyCode::KeyR => b'*' as i32,
        KeyCode::BracketRight | KeyCode::Backslash | KeyCode::KeyF => b'#' as i32,

        _ => return None,
    })
}
