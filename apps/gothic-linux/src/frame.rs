//! Framebuffer analysis shared by the CLI headless run and the R3 smoke test, so
//! both judge "a real frame" by exactly the same rule.

use std::collections::HashSet;

use gothic_me::Image;

/// `Image::create_mutable` fills opaque white; an unpainted (skipped) frame keeps it.
const WHITE: u32 = 0xFFFF_FFFF;

/// Coarse pixel statistics of a painted frame.
#[derive(Debug, Clone, Copy)]
pub struct FrameStats {
    /// Distinct ARGB values in the frame.
    pub distinct: usize,
    /// Pixels equal to the unpainted initial white.
    pub white: usize,
    /// The most common single colour's pixel count (the dominant fill).
    pub dominant: usize,
    /// Total pixels.
    pub total: usize,
}

/// Measure a framebuffer.
pub fn analyze(img: &Image) -> FrameStats {
    let px = img.pixels();
    let total = px.len();
    let distinct: HashSet<u32> = px.iter().copied().collect();
    let mut counts: std::collections::HashMap<u32, usize> = std::collections::HashMap::new();
    let mut white = 0usize;
    for &p in px {
        *counts.entry(p).or_insert(0) += 1;
        if p == WHITE {
            white += 1;
        }
    }
    let dominant = counts.values().copied().max().unwrap_or(0);
    FrameStats {
        distinct: distinct.len(),
        white,
        dominant,
        total,
    }
}

impl FrameStats {
    /// A real, non-blank frame: several distinct colours, no leftover unpainted
    /// white, and not a single flat fill. A blank framebuffer (all white, one
    /// colour) fails every clause — the R3 proven-red control.
    pub fn is_real_frame(&self) -> bool {
        self.distinct >= 5 && self.white == 0 && self.dominant < self.total
    }
}
