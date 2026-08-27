//! `HG` random accessors — the three RNG helpers the whole game rolls through.
//!
//! Implementation #1: strict transliteration. Provably the same program as the
//! recovered Java, NOT idiomatic Rust — do not refactor (docs/TRANSLITERATION.md).
//! Source: `_reference/decompiled/handygames_en_v10` class `HG` (GameShell),
//! methods `HG.b:(II)I`, `HG.e:(I)I`, `HG.c:()I` (cfr lines 278-301).
//! Numeric shapes verified against `_reference/numeric-shapes.json` (R8):
//! `random_in_range` = [isub,iadd,iand,irem,iadd]; `random_below` = [iand,irem];
//! `random_nonnegative` = [iand].

use crate::game::Game;
use gothic_jvm::java_rem;

/// `HG.b:(II)I` — `random_in_range`. A uniform int in `[min, max]` inclusive;
/// swaps the bounds if reversed, and returns `min` when they are equal.
///
/// `n3` (the span) is `(max - min) + 1`; `% n3` can only trap at the full
/// `[i32::MIN, i32::MAX]` range (`n3` wraps to 0), which the game never asks for
/// — an unguarded `ArithmeticException` there would kill the MIDlet, so a panic
/// is faithful.
// Faithful temp-swap: `n3` is a real local in the bytecode (`n3 = n; n = n2;
// n2 = n3;`), not idiomatic `mem::swap`.
#[allow(clippy::manual_swap)]
pub fn random_in_range(g: &mut Game, mut n: i32, mut n2: i32) -> i32 {
    if n2 == n {
        return n;
    }
    if n2 < n {
        let n3 = n;
        n = n2;
        n2 = n3;
    }
    let n3 = n2.wrapping_sub(n).wrapping_add(1);
    let r = g.shell.rng.next_int() & i32::MAX;
    n.wrapping_add(java_rem(r, n3).expect("random_in_range: span (max-min+1) is non-zero"))
}

/// `HG.e:(I)I` — `random_below`. A uniform int in `[0, n)`, or 0 when `n <= 0`.
pub fn random_below(g: &mut Game, n: i32) -> i32 {
    if n <= 0 {
        return 0;
    }
    let r = g.shell.rng.next_int() & i32::MAX;
    java_rem(r, n).expect("random_below: n > 0 guaranteed above")
}

/// `HG.c:()I` — `random_nonnegative`. `nextInt()` with the sign bit cleared.
pub fn random_nonnegative(g: &mut Game) -> i32 {
    g.shell.rng.next_int() & i32::MAX
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jrandom::JavaRandom;

    /// Hand-computed against the reference `java.util.Random(0)` sequence
    /// (`-1155484576, -723955400, 1033096058`). Each derived helper is checked
    /// against the exact value Java would return.
    #[test]
    fn helpers_match_hand_computed_java_values() {
        // random_nonnegative = nextInt() & 0x7FFFFFFF.
        let mut g = Game::default();
        g.shell.rng = JavaRandom::with_seed(0);
        // -1155484576 & 0x7FFFFFFF
        assert_eq!(random_nonnegative(&mut g), (-1155484576i32) & i32::MAX);

        // random_below(100): (nextInt() & MAX) % 100 on the FIRST draw of seed 0.
        let mut g = Game::default();
        g.shell.rng = JavaRandom::with_seed(0);
        let expected = ((-1155484576i32) & i32::MAX) % 100;
        assert_eq!(random_below(&mut g, 100), expected);
        assert!((0..100).contains(&expected));

        // random_in_range(10, 20): 10 + (nextInt() & MAX) % 11.
        let mut g = Game::default();
        g.shell.rng = JavaRandom::with_seed(0);
        let expected = 10 + (((-1155484576i32) & i32::MAX) % 11);
        assert_eq!(random_in_range(&mut g, 10, 20), expected);
    }

    #[test]
    fn random_below_is_zero_for_non_positive() {
        let mut g = Game::default();
        g.shell.rng = JavaRandom::with_seed(0);
        assert_eq!(random_below(&mut g, 0), 0);
        assert_eq!(random_below(&mut g, -5), 0);
    }

    #[test]
    fn random_in_range_swaps_reversed_bounds_and_pins_equal() {
        let mut g = Game::default();
        g.shell.rng = JavaRandom::with_seed(0);
        assert_eq!(random_in_range(&mut g, 7, 7), 7); // equal bounds, no draw
                                                      // Reversed bounds give the same distribution as ordered ones.
        let mut a = Game::default();
        a.shell.rng = JavaRandom::with_seed(123);
        let mut b = Game::default();
        b.shell.rng = JavaRandom::with_seed(123);
        assert_eq!(
            random_in_range(&mut a, 5, 15),
            random_in_range(&mut b, 15, 5)
        );
    }
}
