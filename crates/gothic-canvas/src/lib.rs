//! A neutral 2D ARGB pixel buffer shared across the workspace.
//!
//! This is the one owner of the `Image` type and `source_over` compositing.
//! It has no game or device-runtime semantics, so both the production content
//! pipeline (`gothic-content`) and the transliteration device runtime
//! (`gothic-me`, which surfaces it as `javax.microedition.lcdui.Image`) depend
//! on it without production depending on the `transliteration/` tree.
//!
//! Images are either immutable (decoded from PNG bytes) or mutable
//! (`createImage(w, h)`); mutability is a flag the drawing API checks.

/// A packed 0xAARRGGBB pixel. MIDP's fully-opaque default is `0xFF000000`.
pub type Argb = u32;

/// An `Image`: a width×height ARGB buffer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    width: i32,
    height: i32,
    pixels: Vec<Argb>,
    mutable: bool,
}

impl Image {
    /// `Image.createImage(int width, int height)` — a mutable image filled
    /// white and fully opaque, per the MIDP contract.
    pub fn create_mutable(width: i32, height: i32) -> Self {
        assert!(
            width > 0 && height > 0,
            "MIDP createImage requires positive dimensions"
        );
        Self {
            width,
            height,
            pixels: vec![0xFFFF_FFFF; (width * height) as usize],
            mutable: true,
        }
    }

    /// An immutable image from already-decoded ARGB pixels (PNG decoding lives
    /// in the resource layer, not here). Length must be `width * height`.
    pub fn from_argb(width: i32, height: i32, pixels: Vec<Argb>) -> Self {
        assert_eq!(
            pixels.len(),
            (width * height) as usize,
            "pixel count mismatch"
        );
        Self {
            width,
            height,
            pixels,
            mutable: false,
        }
    }

    pub fn width(&self) -> i32 {
        self.width
    }

    pub fn height(&self) -> i32 {
        self.height
    }

    pub fn is_mutable(&self) -> bool {
        self.mutable
    }

    pub fn pixels(&self) -> &[Argb] {
        &self.pixels
    }

    pub fn pixels_mut(&mut self) -> &mut [Argb] {
        &mut self.pixels
    }

    /// Read one pixel, or `None` if out of bounds.
    pub fn get(&self, x: i32, y: i32) -> Option<Argb> {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return None;
        }
        Some(self.pixels[(y * self.width + x) as usize])
    }

    /// Write one pixel if in bounds (silently clipped otherwise, matching the
    /// way drawing operations clip to the image edge).
    #[inline]
    pub fn set(&mut self, x: i32, y: i32, argb: Argb) {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return;
        }
        self.pixels[(y * self.width + x) as usize] = argb;
    }

    /// Source-over alpha composite of `src` onto the pixel at (x, y).
    /// Used by sprite blitting where the source carries per-pixel alpha.
    #[inline]
    pub fn blend(&mut self, x: i32, y: i32, src: Argb) {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return;
        }
        let idx = (y * self.width + x) as usize;
        self.pixels[idx] = source_over(src, self.pixels[idx]);
    }
}

/// Source-over compositing of two ARGB pixels: `src` over `dst`.
/// Fast-paths the opaque and transparent cases (the common ones for sprites).
#[inline]
pub fn source_over(src: Argb, dst: Argb) -> Argb {
    let sa = (src >> 24) & 0xFF;
    if sa == 0xFF {
        return src;
    }
    if sa == 0 {
        return dst;
    }
    let inv = 255 - sa;
    let sr = (src >> 16) & 0xFF;
    let sg = (src >> 8) & 0xFF;
    let sb = src & 0xFF;
    let da = (dst >> 24) & 0xFF;
    let dr = (dst >> 16) & 0xFF;
    let dg = (dst >> 8) & 0xFF;
    let db = dst & 0xFF;
    // Standard integer source-over with rounding.
    let out_a = sa + da * inv / 255;
    let out_r = (sr * sa + dr * inv) / 255;
    let out_g = (sg * sa + dg * inv) / 255;
    let out_b = (sb * sa + db * inv) / 255;
    (out_a << 24) | (out_r << 16) | (out_g << 8) | out_b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mutable_image_starts_opaque_white() {
        let img = Image::create_mutable(4, 3);
        assert_eq!(img.width(), 4);
        assert_eq!(img.height(), 3);
        assert!(img.is_mutable());
        assert_eq!(img.get(0, 0), Some(0xFFFF_FFFF));
        assert_eq!(img.get(4, 0), None); // out of bounds
    }

    #[test]
    fn set_clips_silently_out_of_bounds() {
        let mut img = Image::create_mutable(2, 2);
        img.set(-1, 0, 0xFF00_0000);
        img.set(0, 5, 0xFF00_0000);
        img.set(1, 1, 0xFF00_00FF);
        assert_eq!(img.get(1, 1), Some(0xFF00_00FF));
    }

    #[test]
    fn source_over_fast_paths_and_blend() {
        assert_eq!(source_over(0xFF12_3456, 0x0000_0000), 0xFF12_3456); // opaque src
        assert_eq!(source_over(0x0012_3456, 0xFFAB_CDEF), 0xFFAB_CDEF); // transparent src
                                                                        // 50% red over blue -> roughly half-and-half.
        let out = source_over(0x80FF_0000, 0xFF00_00FF);
        assert_eq!((out >> 24) & 0xFF, 0xFF); // over an opaque dst stays opaque
        assert!((out >> 16) & 0xFF >= 0x7F); // meaningful red contribution
        assert!(out & 0xFF >= 0x7F); // remaining blue
    }
}
