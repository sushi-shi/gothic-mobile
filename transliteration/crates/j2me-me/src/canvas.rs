//! `com.nokia.mid.ui.FullCanvas`, `javax.microedition.lcdui.Display`, and the
//! **MIDP serialized paint/input queue** the game shell runs on (R9).
//!
//! The game canvas is `c extends FullCanvas implements Runnable`: a fullscreen
//! surface with no soft-key labels. Its own thread loops
//! `update; repaint(); serviceRepaints(); sleep(~110ms)` while the system
//! delivers `keyPressed`/`keyReleased` from the codes below. `HG` shows it with
//! `Display.getDisplay(this).setCurrent(canvas)`.
//!
//! ## The one ordering rule that matters (R9)
//! A MIDP `Canvas` has a **single serial event queue**: paint and input events
//! are delivered one at a time, and a **repaint that is owed is serviced before
//! the next key is routed** (`docs/DEVICE_RUNTIME.md`: "service owed repaints
//! before routing key input"). The host drives this queue by feeding
//! [`Canvas::key_pressed`] / [`Canvas::key_released`] / [`Canvas::request_repaint`]
//! and pulling [`Canvas::poll_event`]; `poll_event` returns an owed
//! [`CanvasEvent::Paint`] before any queued key, so a host can never deliver a
//! key ahead of the pending paint. That single guarantee is the fix for the
//! most common J2ME-port bug (a key applied against a frame that was never
//! repainted). Nothing here retains a framebuffer between paints — every
//! `Paint` must fully redraw (the caller repaints or restores).

use gothic_jvm::JavaError;

// --- Nokia FullCanvas / MIDP Canvas key codes (closed set, R10) ----------------

/// `FullCanvas.KEY_UP`.
pub const KEY_UP: i32 = -1;
/// `FullCanvas.KEY_DOWN`.
pub const KEY_DOWN: i32 = -2;
/// `FullCanvas.KEY_LEFT`.
pub const KEY_LEFT: i32 = -3;
/// `FullCanvas.KEY_RIGHT`.
pub const KEY_RIGHT: i32 = -4;
/// The centre select / fire key (`-5` on Nokia FullCanvas devices; the game
/// maps it to its action index 4).
pub const KEY_FIRE: i32 = -5;
/// `FullCanvas.KEY_SOFTKEY1` — the left soft key.
pub const KEY_SOFTKEY1: i32 = -6;
/// `FullCanvas.KEY_SOFTKEY2` — the right soft key.
pub const KEY_SOFTKEY2: i32 = -7;
/// `FullCanvas.KEY_SEND` — the green/call key (not used by the game; part of
/// the Nokia vocabulary so a stray code resolves rather than being rejected).
pub const KEY_SEND: i32 = -10;
/// `FullCanvas.KEY_END` — the red/end key (not used by the game).
pub const KEY_END: i32 = -11;

/// A resolved key. The number/`*`/`#` keys carry their MIDP `KEY_NUM*` /
/// `KEY_STAR` / `KEY_POUND` Unicode values (`'0'..'9'`, `'*'`, `'#'`), which is
/// exactly what the game's `keyPressed` switch compares against.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Up,
    Down,
    Left,
    Right,
    Fire,
    SoftLeft,
    SoftRight,
    Send,
    End,
    /// A digit key, `0..=9`.
    Num(u8),
    Star,
    Pound,
}

impl Key {
    /// Resolve a raw key code the host reports, rejecting anything outside the
    /// vocabulary the game handles (R10) — a misread code can never be routed
    /// as the wrong action.
    pub fn from_raw(code: i32) -> Result<Key, JavaError> {
        Ok(match code {
            KEY_UP => Key::Up,
            KEY_DOWN => Key::Down,
            KEY_LEFT => Key::Left,
            KEY_RIGHT => Key::Right,
            KEY_FIRE => Key::Fire,
            KEY_SOFTKEY1 => Key::SoftLeft,
            KEY_SOFTKEY2 => Key::SoftRight,
            KEY_SEND => Key::Send,
            KEY_END => Key::End,
            35 => Key::Pound, // '#'
            42 => Key::Star,  // '*'
            48..=57 => Key::Num((code - 48) as u8),
            _ => return Err(JavaError::IllegalArgument("unknown Nokia key code")),
        })
    }

    /// The raw code this key delivers as — the value the transliterated
    /// `keyPressed(int)` switch receives (inverse of [`Key::from_raw`]).
    pub fn to_raw(self) -> i32 {
        match self {
            Key::Up => KEY_UP,
            Key::Down => KEY_DOWN,
            Key::Left => KEY_LEFT,
            Key::Right => KEY_RIGHT,
            Key::Fire => KEY_FIRE,
            Key::SoftLeft => KEY_SOFTKEY1,
            Key::SoftRight => KEY_SOFTKEY2,
            Key::Send => KEY_SEND,
            Key::End => KEY_END,
            Key::Num(d) => 48 + d as i32,
            Key::Star => 42,
            Key::Pound => 35,
        }
    }
}

/// One event the serial queue hands the game, in dispatch order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CanvasEvent {
    /// Service the owed repaint — call `c.paint(Graphics)` now. No framebuffer
    /// is retained; the paint must fully redraw.
    Paint,
    /// Route `c.keyPressed(key.to_raw())`.
    KeyPressed(Key),
    /// Route `c.keyReleased(key.to_raw())`.
    KeyReleased(Key),
}

/// A `FullCanvas`: fullscreen dimensions plus the serial paint/input queue.
///
/// The queue holds key events in arrival order; the pending repaint is a single
/// coalesced flag (MIDP collapses repeated `repaint()`s into one owed paint).
/// [`Canvas::poll_event`] enforces the R9 rule: an owed paint outranks any
/// queued key.
#[derive(Debug)]
pub struct Canvas {
    width: i32,
    height: i32,
    shown: bool,
    repaint_owed: bool,
    input: std::collections::VecDeque<CanvasEvent>,
}

impl Canvas {
    /// A fullscreen canvas of the host's dimensions, not yet shown, with an
    /// empty queue and no owed paint.
    pub fn new(width: i32, height: i32) -> Canvas {
        Canvas {
            width,
            height,
            shown: false,
            repaint_owed: false,
            input: std::collections::VecDeque::new(),
        }
    }

    /// `getWidth()` — the game reads this into `aC` in `c`'s constructor.
    pub fn get_width(&self) -> i32 {
        self.width
    }

    /// `getHeight()` — the game reads this into `l` in `c`'s constructor.
    pub fn get_height(&self) -> i32 {
        self.height
    }

    /// Whether the canvas is currently the shown displayable (`showNotify`
    /// delivered, `hideNotify` not yet).
    pub fn is_shown(&self) -> bool {
        self.shown
    }

    // --- the host-facing event feed -------------------------------------------

    /// `repaint()` — mark that a paint is owed. Coalescing and idempotent: any
    /// number of requests before the paint runs collapse to one owed paint,
    /// matching MIDP.
    pub fn request_repaint(&mut self) {
        self.repaint_owed = true;
    }

    /// Whether a paint is currently owed.
    pub fn repaint_owed(&self) -> bool {
        self.repaint_owed
    }

    /// Feed a `keyPressed` from the host. Rejects a code outside the game's
    /// vocabulary (R10) instead of enqueuing a bogus event.
    pub fn key_pressed(&mut self, code: i32) -> Result<(), JavaError> {
        let key = Key::from_raw(code)?;
        self.input.push_back(CanvasEvent::KeyPressed(key));
        Ok(())
    }

    /// Feed a `keyReleased` from the host.
    pub fn key_released(&mut self, code: i32) -> Result<(), JavaError> {
        let key = Key::from_raw(code)?;
        self.input.push_back(CanvasEvent::KeyReleased(key));
        Ok(())
    }

    /// Number of key events waiting behind any owed paint (test/host
    /// introspection).
    pub fn pending_input_len(&self) -> usize {
        self.input.len()
    }

    // --- the serial dispatch --------------------------------------------------

    /// Pull the next event to dispatch. **R9: an owed repaint is returned
    /// before any queued key** — the host services [`CanvasEvent::Paint`]
    /// (calls `c.paint`) before routing the next `keyPressed`/`keyReleased`.
    /// Returns `None` when idle (no owed paint, no queued input).
    pub fn poll_event(&mut self) -> Option<CanvasEvent> {
        if self.repaint_owed {
            self.repaint_owed = false;
            return Some(CanvasEvent::Paint);
        }
        self.input.pop_front()
    }

    /// `serviceRepaints()` — block until any owed paint has been serviced.
    /// Modelled synchronously: consumes the owed-paint flag and returns whether
    /// a paint is now due (the host runs `c.paint` when `true`). The game calls
    /// this right after `repaint()` in its run loop, painting each frame
    /// synchronously.
    #[must_use = "the host must run c.paint when this returns true"]
    pub fn service_repaints(&mut self) -> bool {
        std::mem::take(&mut self.repaint_owed)
    }

    /// `showNotify()` path — becoming the current displayable makes the canvas
    /// visible and schedules an initial paint (MIDP repaints a newly shown
    /// canvas). Driven by [`Display::set_current`].
    pub fn show_notify(&mut self) {
        self.shown = true;
        self.request_repaint();
    }

    /// `hideNotify()` path — the canvas is no longer visible.
    pub fn hide_notify(&mut self) {
        self.shown = false;
    }
}

/// The base type of anything `Display.setCurrent` can show. The game has a
/// single displayable — the `FullCanvas` — so [`Canvas`] is the only
/// implementor; the trait names the MIDP `Displayable` surface (dimensions).
pub trait Displayable {
    fn width(&self) -> i32;
    fn height(&self) -> i32;
}

impl Displayable for Canvas {
    fn width(&self) -> i32 {
        self.width
    }
    fn height(&self) -> i32 {
        self.height
    }
}

/// `javax.microedition.lcdui.Display` — the per-MIDlet display. The game uses
/// exactly `Display.getDisplay(midlet).setCurrent(canvas)`; this models that
/// lifecycle without owning the canvas (the canvas lives in the game shell).
#[derive(Debug, Default)]
pub struct Display {
    has_current: bool,
}

impl Display {
    /// `Display.getDisplay(MIDlet)` — the display for the MIDlet. One display
    /// exists per MIDlet; here it is a fresh handle the shell keeps.
    pub fn get_display() -> Display {
        Display::default()
    }

    /// `setCurrent(Displayable)` — make `canvas` the shown displayable. Fires
    /// its `showNotify` (visible + an initial owed paint), so the very first
    /// thing the host services is that paint, before any key (R9).
    pub fn set_current(&mut self, canvas: &mut Canvas) {
        self.has_current = true;
        canvas.show_notify();
    }

    /// `getCurrent()` presence — whether a displayable has been set current.
    pub fn is_showing(&self) -> bool {
        self.has_current
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_codes_map_and_reject_unknown() {
        assert_eq!(Key::from_raw(-1).unwrap(), Key::Up);
        assert_eq!(Key::from_raw(-3).unwrap(), Key::Left);
        assert_eq!(Key::from_raw(-5).unwrap(), Key::Fire);
        assert_eq!(Key::from_raw(-6).unwrap(), Key::SoftLeft);
        assert_eq!(Key::from_raw(-7).unwrap(), Key::SoftRight);
        assert_eq!(Key::from_raw(48).unwrap(), Key::Num(0));
        assert_eq!(Key::from_raw(57).unwrap(), Key::Num(9));
        assert_eq!(Key::from_raw(35).unwrap(), Key::Pound);
        assert_eq!(Key::from_raw(42).unwrap(), Key::Star);
        // Unknown codes are rejected, not routed as some default (R3 can-fail).
        assert!(Key::from_raw(0).is_err());
        assert!(Key::from_raw(-8).is_err());
        assert!(Key::from_raw(58).is_err());
        assert!(Key::from_raw(999).is_err());
    }

    #[test]
    fn raw_round_trips_so_the_game_switch_sees_original_codes() {
        for code in [-1, -2, -3, -4, -5, -6, -7, -10, -11, 35, 42, 48, 53, 57] {
            assert_eq!(Key::from_raw(code).unwrap().to_raw(), code);
        }
    }

    #[test]
    fn key_pressed_rejects_unknown_codes() {
        let mut c = Canvas::new(240, 320);
        assert!(c.key_pressed(-99).is_err());
        assert_eq!(c.pending_input_len(), 0); // nothing bogus enqueued
        assert!(c.key_pressed(-1).is_ok());
        assert_eq!(c.pending_input_len(), 1);
    }

    #[test]
    fn owed_paint_is_serviced_before_the_next_key() {
        // R9: a key delivered WHILE a repaint is owed is queued behind the
        // paint. The paint comes out first.
        let mut c = Canvas::new(240, 320);
        c.request_repaint();
        c.key_pressed(KEY_UP).unwrap(); // arrives with a paint already owed

        // Perturbation control (R3): the key really is sitting in the input
        // queue — if `poll_event` drained input before the owed paint, the
        // first event would be the key and this assertion would go red.
        assert_eq!(c.pending_input_len(), 1);

        assert_eq!(c.poll_event(), Some(CanvasEvent::Paint));
        assert_eq!(c.poll_event(), Some(CanvasEvent::KeyPressed(Key::Up)));
        assert_eq!(c.poll_event(), None);
    }

    #[test]
    fn multiple_repaints_coalesce_to_one_paint() {
        let mut c = Canvas::new(240, 320);
        c.request_repaint();
        c.request_repaint();
        c.request_repaint();
        assert_eq!(c.poll_event(), Some(CanvasEvent::Paint));
        assert_eq!(c.poll_event(), None); // only one paint owed
    }

    #[test]
    fn keys_dispatch_in_arrival_order_once_no_paint_is_owed() {
        let mut c = Canvas::new(240, 320);
        c.key_pressed(KEY_LEFT).unwrap();
        c.key_released(KEY_LEFT).unwrap();
        c.key_pressed(KEY_FIRE).unwrap();
        assert_eq!(c.poll_event(), Some(CanvasEvent::KeyPressed(Key::Left)));
        assert_eq!(c.poll_event(), Some(CanvasEvent::KeyReleased(Key::Left)));
        assert_eq!(c.poll_event(), Some(CanvasEvent::KeyPressed(Key::Fire)));
        assert_eq!(c.poll_event(), None);
    }

    #[test]
    fn service_repaints_consumes_the_owed_paint_synchronously() {
        // The game's run loop: repaint(); serviceRepaints();
        let mut c = Canvas::new(240, 320);
        c.request_repaint();
        assert!(c.service_repaints()); // a paint was due -> host paints now
        assert!(!c.repaint_owed());
        assert_eq!(c.poll_event(), None); // already serviced; no duplicate paint
        assert!(!c.service_repaints()); // nothing owed now
    }

    #[test]
    fn set_current_shows_and_schedules_the_first_paint() {
        let mut d = Display::get_display();
        let mut c = Canvas::new(176, 208);
        assert!(!c.is_shown());
        d.set_current(&mut c);
        assert!(d.is_showing());
        assert!(c.is_shown());
        // The first serviced event after becoming current is the paint (R9),
        // even if a key was already waiting.
        c.key_pressed(KEY_FIRE).unwrap();
        assert_eq!(c.poll_event(), Some(CanvasEvent::Paint));
        assert_eq!(c.poll_event(), Some(CanvasEvent::KeyPressed(Key::Fire)));
    }

    #[test]
    fn hide_notify_clears_shown() {
        let mut c = Canvas::new(240, 320);
        c.show_notify();
        assert!(c.is_shown());
        c.hide_notify();
        assert!(!c.is_shown());
    }
}
