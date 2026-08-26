//! JVM primitive semantics for the strict transliteration.
//!
//! The transliterated game (`gothic-game-xlat`) must be *provably the same
//! program* as the recovered Java. Java integer arithmetic differs from Rust's
//! in ways that silently change behavior unless reproduced exactly (see
//! `docs/TRANSLITERATION.md`, rulebook R8):
//!
//! - `byte`/`short` promote to `int` before arithmetic; the cast back narrows.
//! - `+ - *` wrap on overflow (Rust panics in debug, which is itself a
//!   divergence signal, but release must wrap the Java way).
//! - `a / b` and `a % b` overflow only at `i32::MIN / -1` (Java yields
//!   `i32::MIN` and `0`; Rust panics).
//! - shift counts are masked (5 bits for `int`, 6 for `long`).
//!
//! This crate is ordinary, idiomatic Rust whose *observable behavior* matches
//! the JVM spec. It is game-independent.

use std::fmt;

/// The exceptions a transliterated method can raise. A method the original
/// wraps in `try/catch` returns `Result<_, JavaError>`; the call site does what
/// the catch block did. A method the original does not guard may panic — that
/// is faithful (the MIDlet would have died too).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JavaError {
    NullPointer,
    ArrayIndexOutOfBounds { index: i32, length: i32 },
    Arithmetic,
    IllegalArgument(&'static str),
    ClassCast,
    Io(String),
    RecordStore(String),
    Media(String),
}

impl fmt::Display for JavaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            JavaError::NullPointer => write!(f, "NullPointerException"),
            JavaError::ArrayIndexOutOfBounds { index, length } => write!(
                f,
                "ArrayIndexOutOfBoundsException: index {index} out of bounds for length {length}"
            ),
            JavaError::Arithmetic => write!(f, "ArithmeticException"),
            JavaError::IllegalArgument(m) => write!(f, "IllegalArgumentException: {m}"),
            JavaError::ClassCast => write!(f, "ClassCastException"),
            JavaError::Io(m) => write!(f, "IOException: {m}"),
            JavaError::RecordStore(m) => write!(f, "RecordStoreException: {m}"),
            JavaError::Media(m) => write!(f, "MediaException: {m}"),
        }
    }
}

impl std::error::Error for JavaError {}

/// Java `int` division. Differs from Rust only at `i32::MIN / -1`, where Java
/// yields `i32::MIN` and Rust panics. Division by zero still raises
/// `ArithmeticException` (the caller decides whether the original guarded it).
#[inline]
pub fn java_div(a: i32, b: i32) -> Result<i32, JavaError> {
    if b == 0 {
        return Err(JavaError::Arithmetic);
    }
    Ok(a.wrapping_div(b))
}

/// Java `int` remainder. `i32::MIN % -1 == 0` in Java (Rust panics); sign
/// follows the dividend, which already matches Rust.
#[inline]
pub fn java_rem(a: i32, b: i32) -> Result<i32, JavaError> {
    if b == 0 {
        return Err(JavaError::Arithmetic);
    }
    Ok(a.wrapping_rem(b))
}

/// Java `long` division (same overflow case as `java_div`).
#[inline]
pub fn java_ldiv(a: i64, b: i64) -> Result<i64, JavaError> {
    if b == 0 {
        return Err(JavaError::Arithmetic);
    }
    Ok(a.wrapping_div(b))
}

/// Java `long` remainder.
#[inline]
pub fn java_lrem(a: i64, b: i64) -> Result<i64, JavaError> {
    if b == 0 {
        return Err(JavaError::Arithmetic);
    }
    Ok(a.wrapping_rem(b))
}

/// Java `int` left shift: the count is masked to 5 bits.
#[inline]
pub fn ishl(x: i32, n: i32) -> i32 {
    x.wrapping_shl(n as u32)
}

/// Java `int` arithmetic right shift: the count is masked to 5 bits.
#[inline]
pub fn ishr(x: i32, n: i32) -> i32 {
    x.wrapping_shr(n as u32)
}

/// Java `int` unsigned right shift `>>>`: mask the count, shift as unsigned.
#[inline]
pub fn iushr(x: i32, n: i32) -> i32 {
    ((x as u32) >> (n & 31)) as i32
}

/// Java `long` left shift: the count is masked to 6 bits.
#[inline]
pub fn lshl(x: i64, n: i32) -> i64 {
    x.wrapping_shl(n as u32)
}

/// Injectable clock. `System.currentTimeMillis()` never appears in
/// transliterated code — it routes through here so a run can be made
/// deterministic (a `VirtualClock` in traces and tests).
pub trait Clock {
    fn current_time_millis(&self) -> i64;
}

/// Production clock: real wall time.
#[derive(Debug, Default, Clone, Copy)]
pub struct WallClock;

impl Clock for WallClock {
    fn current_time_millis(&self) -> i64 {
        use std::time::{SystemTime, UNIX_EPOCH};
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0)
    }
}

/// Deterministic clock for traces and tests; advanced explicitly.
#[derive(Debug, Default)]
pub struct VirtualClock {
    millis: std::cell::Cell<i64>,
}

impl VirtualClock {
    pub fn new(start_millis: i64) -> Self {
        Self {
            millis: std::cell::Cell::new(start_millis),
        }
    }
    pub fn advance(&self, delta_millis: i64) {
        self.millis
            .set(self.millis.get().wrapping_add(delta_millis));
    }
    pub fn set(&self, millis: i64) {
        self.millis.set(millis);
    }
}

impl Clock for VirtualClock {
    fn current_time_millis(&self) -> i64 {
        self.millis.get()
    }
}

/// Checked array read reproducing Java's `ArrayIndexOutOfBoundsException`.
/// Use inside a region the original guarded with `try/catch`; outside one,
/// index directly (a panic is then faithful).
#[macro_export]
macro_rules! jget {
    ($arr:expr, $idx:expr) => {{
        let idx: i32 = $idx;
        let len = $arr.len();
        if idx < 0 || (idx as usize) >= len {
            Err($crate::JavaError::ArrayIndexOutOfBounds {
                index: idx,
                length: len as i32,
            })
        } else {
            Ok($arr[idx as usize])
        }
    }};
}

/// Checked array write counterpart to [`jget!`].
#[macro_export]
macro_rules! jset {
    ($arr:expr, $idx:expr, $val:expr) => {{
        let idx: i32 = $idx;
        let len = $arr.len();
        if idx < 0 || (idx as usize) >= len {
            Err($crate::JavaError::ArrayIndexOutOfBounds {
                index: idx,
                length: len as i32,
            })
        } else {
            $arr[idx as usize] = $val;
            Ok(())
        }
    }};
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn division_overflow_matches_java() {
        // Java: i32::MIN / -1 == i32::MIN (no overflow trap); Rust would panic.
        assert_eq!(java_div(i32::MIN, -1), Ok(i32::MIN));
        assert_eq!(java_rem(i32::MIN, -1), Ok(0));
        assert_eq!(java_div(7, 2), Ok(3));
        assert_eq!(java_rem(-7, 2), Ok(-1)); // sign follows dividend
        assert_eq!(java_div(1, 0), Err(JavaError::Arithmetic));
    }

    #[test]
    fn unsigned_shift_masks_and_zero_fills() {
        // >>> fills with zero and masks the count to 5 bits.
        assert_eq!(iushr(-1, 28), 0x0000_000F);
        assert_eq!(iushr(-1, 32), -1); // 32 & 31 == 0 -> no shift, Java semantics
        assert_eq!(ishl(1, 33), 2); // 33 & 31 == 1
    }

    #[test]
    fn virtual_clock_is_deterministic() {
        let c = VirtualClock::new(1000);
        assert_eq!(c.current_time_millis(), 1000);
        c.advance(250);
        assert_eq!(c.current_time_millis(), 1250);
    }

    #[test]
    fn checked_array_access_reports_bounds() {
        let mut a = [10i32, 20, 30];
        assert_eq!(jget!(a, 1), Ok(20));
        assert_eq!(
            jget!(a, 5),
            Err(JavaError::ArrayIndexOutOfBounds {
                index: 5,
                length: 3
            })
        );
        assert_eq!(
            jget!(a, -1),
            Err(JavaError::ArrayIndexOutOfBounds {
                index: -1,
                length: 3
            })
        );
        assert!(jset!(a, 0, 99).is_ok());
        assert_eq!(a[0], 99);
    }
}
