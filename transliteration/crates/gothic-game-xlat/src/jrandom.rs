//! `java.util.Random` — the exact 48-bit linear-congruential generator behind
//! `HG.rng`. The game's `random_in_range` / `random_below` / `random_nonnegative`
//! call `rng.nextInt()`; to be *provably the same program* the sequence must be
//! bit-for-bit Java's, so this reproduces the algorithm from the JDK spec.
//!
//! Implementation #1 support: a JVM-primitive the transliteration relies on (it
//! belongs to the `java.util` runtime, not to the game). Seedable so a run can be
//! made deterministic — the oracle rule "seed nondeterminism" (R3). Production
//! `new Random()` seeds from wall time, which no transliteration can match; the
//! host seeds this explicitly.

/// `java.util.Random`. The state is the 48-bit `seed`; `nextInt()` is `next(32)`.
#[derive(Debug, Clone)]
pub struct JavaRandom {
    seed: i64,
}

const MULTIPLIER: i64 = 0x5DEECE66D;
const ADDEND: i64 = 0xB;
const MASK: i64 = (1 << 48) - 1;

impl JavaRandom {
    /// `new Random(seed)` — scrambles the seed exactly as the JDK does.
    pub fn with_seed(seed: i64) -> Self {
        Self {
            seed: (seed ^ MULTIPLIER) & MASK,
        }
    }

    /// `setSeed(seed)`.
    pub fn set_seed(&mut self, seed: i64) {
        self.seed = (seed ^ MULTIPLIER) & MASK;
    }

    /// `protected int next(int bits)` — advance the LCG and take the top `bits`.
    fn next(&mut self, bits: i32) -> i32 {
        self.seed = (self.seed.wrapping_mul(MULTIPLIER).wrapping_add(ADDEND)) & MASK;
        // Java: `(int)(seed >>> (48 - bits))`. `seed` is a masked non-negative
        // 48-bit value; the unsigned shift then narrowing to int matches
        // `(u64 >> n) as i32`.
        ((self.seed as u64) >> (48 - bits)) as i32
    }

    /// `nextInt()` — a uniformly distributed 32-bit `int`.
    pub fn next_int(&mut self) -> i32 {
        self.next(32)
    }
}

impl Default for JavaRandom {
    /// A deterministic default (seed 0). Production overrides the seed at boot;
    /// tests set it explicitly.
    fn default() -> Self {
        JavaRandom::with_seed(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The JDK documents these exact outputs for `new Random(0)`. If the LCG were
    // wrong by one constant the very first value would differ — a real can-fail
    // control (R3).
    #[test]
    fn matches_reference_java_sequence_seed_0() {
        let mut r = JavaRandom::with_seed(0);
        assert_eq!(r.next_int(), -1155484576);
        assert_eq!(r.next_int(), -723955400);
        assert_eq!(r.next_int(), 1033096058);
    }

    #[test]
    fn matches_reference_java_sequence_seed_42() {
        let mut r = JavaRandom::with_seed(42);
        assert_eq!(r.next_int(), -1170105035);
        assert_eq!(r.next_int(), 234785527);
    }

    #[test]
    fn set_seed_restarts_the_sequence() {
        let mut r = JavaRandom::with_seed(0);
        let _ = r.next_int();
        r.set_seed(0);
        assert_eq!(r.next_int(), -1155484576);
    }
}
