//! Game-neutral JVM primitive semantics for strict Java-to-Rust transliteration.
//!
//! Java integer arithmetic differs from Rust's in ways that silently change
//! behavior unless reproduced exactly (see `docs/TRANSLITERATION.md`, rulebook
//! R8):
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
//!
//! ## Two co-existing surfaces (see `docs/J2ME_CRATES.md`)
//!
//! This is the shared `j2me-jvm` crate. It carries the template's canonical
//! surface (`i32_div`, `i32_shl`, `array_ref`, …) **and** the names this port's
//! transliteration was written against (`java_div`, `ishl`, the `jget!`/`jset!`
//! macros, …). The two are semantically identical; the port keeps its names
//! (so its locked crosswalk AST is untouched) while new code can use the
//! canonical ones. Reconciling to a single name set is a logged upstreaming
//! item.

use std::cell::Cell;
use std::fmt;
use std::time::{SystemTime, UNIX_EPOCH};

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

/// `Result<T, JavaError>`, the alias the canonical surface returns.
pub type JavaResult<T> = Result<T, JavaError>;

// ===========================================================================
// Canonical surface (shared template naming).
// ===========================================================================

#[inline]
pub const fn i32_add(left: i32, right: i32) -> i32 {
    left.wrapping_add(right)
}

#[inline]
pub const fn i32_sub(left: i32, right: i32) -> i32 {
    left.wrapping_sub(right)
}

#[inline]
pub const fn i32_mul(left: i32, right: i32) -> i32 {
    left.wrapping_mul(right)
}

/// Java `int` division. Differs from Rust only at `i32::MIN / -1`, where Java
/// yields `i32::MIN` and Rust panics. Division by zero raises `ArithmeticException`.
#[inline]
pub const fn i32_div(left: i32, right: i32) -> JavaResult<i32> {
    if right == 0 {
        Err(JavaError::Arithmetic)
    } else if left == i32::MIN && right == -1 {
        Ok(i32::MIN)
    } else {
        Ok(left / right)
    }
}

/// Java `int` remainder. `i32::MIN % -1 == 0` in Java (Rust panics); sign
/// follows the dividend.
#[inline]
pub const fn i32_rem(left: i32, right: i32) -> JavaResult<i32> {
    if right == 0 {
        Err(JavaError::Arithmetic)
    } else if left == i32::MIN && right == -1 {
        Ok(0)
    } else {
        Ok(left % right)
    }
}

#[inline]
pub const fn i64_add(left: i64, right: i64) -> i64 {
    left.wrapping_add(right)
}

#[inline]
pub const fn i64_sub(left: i64, right: i64) -> i64 {
    left.wrapping_sub(right)
}

#[inline]
pub const fn i64_mul(left: i64, right: i64) -> i64 {
    left.wrapping_mul(right)
}

#[inline]
pub const fn i64_div(left: i64, right: i64) -> JavaResult<i64> {
    if right == 0 {
        Err(JavaError::Arithmetic)
    } else if left == i64::MIN && right == -1 {
        Ok(i64::MIN)
    } else {
        Ok(left / right)
    }
}

#[inline]
pub const fn i64_rem(left: i64, right: i64) -> JavaResult<i64> {
    if right == 0 {
        Err(JavaError::Arithmetic)
    } else if left == i64::MIN && right == -1 {
        Ok(0)
    } else {
        Ok(left % right)
    }
}

/// Java `int` left shift: the count is masked to 5 bits.
#[inline]
pub const fn i32_shl(value: i32, distance: i32) -> i32 {
    value.wrapping_shl((distance & 31) as u32)
}

/// Java `int` arithmetic right shift: the count is masked to 5 bits.
#[inline]
pub const fn i32_shr(value: i32, distance: i32) -> i32 {
    value.wrapping_shr((distance & 31) as u32)
}

/// Java `int` unsigned right shift `>>>`: mask the count, shift as unsigned.
#[inline]
pub const fn i32_ushr(value: i32, distance: i32) -> i32 {
    ((value as u32) >> ((distance & 31) as u32)) as i32
}

/// Java `long` left shift: the count is masked to 6 bits.
#[inline]
pub const fn i64_shl(value: i64, distance: i32) -> i64 {
    value.wrapping_shl((distance & 63) as u32)
}

/// Java `long` arithmetic right shift: the count is masked to 6 bits.
#[inline]
pub const fn i64_shr(value: i64, distance: i32) -> i64 {
    value.wrapping_shr((distance & 63) as u32)
}

/// Java `long` unsigned right shift `>>>`: mask the count, shift as unsigned.
#[inline]
pub const fn i64_ushr(value: i64, distance: i32) -> i64 {
    ((value as u64) >> ((distance & 63) as u32)) as i64
}

/// Narrow an `int` result back to `byte` (Java `(byte) n`).
#[inline]
pub const fn narrow_byte(value: i32) -> i8 {
    value as i8
}

/// Narrow an `int` result back to `short` (Java `(short) n`).
#[inline]
pub const fn narrow_short(value: i32) -> i16 {
    value as i16
}

/// Narrow an `int` result back to `char` (Java `(char) n`; zero-extends in use).
#[inline]
pub const fn narrow_char(value: i32) -> u16 {
    value as u16
}

/// Checked array read reproducing Java's null and bounds checks, returning a
/// reference. Use inside a region the original guarded with `try/catch`.
pub fn array_ref<T>(values: Option<&[T]>, index: i32) -> JavaResult<&T> {
    let values = values.ok_or(JavaError::NullPointer)?;
    let length = values.len() as i32;
    if index < 0 || index >= length {
        Err(JavaError::ArrayIndexOutOfBounds { index, length })
    } else {
        Ok(&values[index as usize])
    }
}

/// Checked array write counterpart to [`array_ref`].
pub fn array_mut<T>(values: Option<&mut [T]>, index: i32) -> JavaResult<&mut T> {
    let values = values.ok_or(JavaError::NullPointer)?;
    let length = values.len() as i32;
    if index < 0 || index >= length {
        Err(JavaError::ArrayIndexOutOfBounds { index, length })
    } else {
        Ok(&mut values[index as usize])
    }
}

/// Checked two-dimensional array write (`values[first][second]`).
pub fn array_2d_mut<T>(
    values: Option<&mut [Vec<T>]>,
    first: i32,
    second: i32,
) -> JavaResult<&mut T> {
    let inner = array_mut(values, first)?;
    array_mut(Some(inner), second)
}

// ===========================================================================
// Gothic-compatibility surface (this port's transliteration is written against
// these names; each is a behaviour-identical synonym of a canonical operation
// above). See docs/J2ME_CRATES.md for the naming reconciliation.
// ===========================================================================

/// Java `int` division. Synonym of [`i32_div`].
#[inline]
pub fn java_div(a: i32, b: i32) -> JavaResult<i32> {
    i32_div(a, b)
}

/// Java `int` remainder. Synonym of [`i32_rem`].
#[inline]
pub fn java_rem(a: i32, b: i32) -> JavaResult<i32> {
    i32_rem(a, b)
}

/// Java `long` division. Synonym of [`i64_div`].
#[inline]
pub fn java_ldiv(a: i64, b: i64) -> JavaResult<i64> {
    i64_div(a, b)
}

/// Java `long` remainder. Synonym of [`i64_rem`].
#[inline]
pub fn java_lrem(a: i64, b: i64) -> JavaResult<i64> {
    i64_rem(a, b)
}

/// Java `int` left shift. Synonym of [`i32_shl`].
#[inline]
pub fn ishl(x: i32, n: i32) -> i32 {
    i32_shl(x, n)
}

/// Java `int` arithmetic right shift. Synonym of [`i32_shr`].
#[inline]
pub fn ishr(x: i32, n: i32) -> i32 {
    i32_shr(x, n)
}

/// Java `int` unsigned right shift. Synonym of [`i32_ushr`].
#[inline]
pub fn iushr(x: i32, n: i32) -> i32 {
    i32_ushr(x, n)
}

/// Java `long` left shift. Synonym of [`i64_shl`].
#[inline]
pub fn lshl(x: i64, n: i32) -> i64 {
    i64_shl(x, n)
}

/// Injectable clock. `System.currentTimeMillis()` never appears in
/// transliterated code — it routes through here so a run can be made
/// deterministic (a `VirtualClock` in traces and tests).
pub trait Clock {
    fn current_time_millis(&self) -> i64;

    /// Advance the clock by `delta_millis`. A no-op for a real wall clock (time
    /// already moves); a deterministic clock (`VirtualClock`) steps its counter.
    /// Lets a driver/test move time forward through a `&dyn Clock` — the
    /// transliteration itself never calls this (it only reads `current_time_millis`).
    fn advance(&self, _delta_millis: i64) {}
}

/// Production clock: real wall time.
#[derive(Debug, Default, Clone, Copy)]
pub struct WallClock;

impl Clock for WallClock {
    fn current_time_millis(&self) -> i64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as i64)
    }
}

/// Deterministic clock for traces and tests; advanced explicitly.
#[derive(Debug, Default)]
pub struct VirtualClock {
    millis: Cell<i64>,
}

impl VirtualClock {
    pub const fn new(start_millis: i64) -> Self {
        Self {
            millis: Cell::new(start_millis),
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
    fn advance(&self, delta_millis: i64) {
        VirtualClock::advance(self, delta_millis);
    }
}

/// Checked array read reproducing Java's `ArrayIndexOutOfBoundsException`,
/// returning a value copy. Use inside a region the original guarded with
/// `try/catch`; outside one, index directly (a panic is then faithful).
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
    fn canonical_arithmetic_and_shifts_match_java_edges() {
        assert_eq!(i32_add(i32::MAX, 1), i32::MIN);
        assert_eq!(i32_div(i32::MIN, -1), Ok(i32::MIN));
        assert_eq!(i32_rem(i32::MIN, -1), Ok(0));
        assert_eq!(i32_div(1, 0), Err(JavaError::Arithmetic));
        assert_eq!(i32_shl(1, 32), 1);
        assert_eq!(i32_ushr(-1, 1), i32::MAX);
        assert_eq!(i64_ushr(-1, 60), 15);
    }

    #[test]
    fn canonical_arrays_check_null_then_signed_bounds() {
        let mut values = [10, 20];
        assert_eq!(array_ref(Some(&values), 1), Ok(&20));
        assert_eq!(array_ref::<i32>(None, 0), Err(JavaError::NullPointer));
        assert_eq!(
            array_mut(Some(&mut values), -1),
            Err(JavaError::ArrayIndexOutOfBounds {
                index: -1,
                length: 2,
            })
        );
    }

    #[test]
    fn gothic_names_agree_with_canonical() {
        // The port's names compute exactly what the canonical ones do.
        assert_eq!(java_div(i32::MIN, -1), i32_div(i32::MIN, -1));
        assert_eq!(java_rem(-7, 2), i32_rem(-7, 2));
        assert_eq!(java_div(7, 2), Ok(3));
        assert_eq!(java_div(1, 0), Err(JavaError::Arithmetic));
        assert_eq!(ishl(1, 33), i32_shl(1, 33)); // 33 & 31 == 1 -> 2
        assert_eq!(ishr(-8, 1), i32_shr(-8, 1));
        assert_eq!(iushr(-1, 28), 0x0000_000F);
        assert_eq!(iushr(-1, 32), -1); // 32 & 31 == 0 -> no shift
        assert_eq!(lshl(1, 65), i64_shl(1, 65)); // 65 & 63 == 1
    }

    #[test]
    fn virtual_clock_is_deterministic() {
        let c = VirtualClock::new(1000);
        assert_eq!(c.current_time_millis(), 1000);
        c.advance(250);
        assert_eq!(c.current_time_millis(), 1250);
    }

    #[test]
    fn checked_array_macros_report_bounds() {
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
