//! `javax.microedition.lcdui.Graphics` over a mutable [`Image`] target.
//!
//! Implemented here: current color, integer translation, a clip rectangle,
//! `fillRect`, `drawLine`, `drawImage` with anchor resolution, the current
//! font (`setFont`/`getFont`, see [`crate::font`]), and `drawString` — anchor
//! positioning plus glyph painting from the built-in substitute face
//! ([`crate::font_glyphs`]; the device ROM font is unrecoverable, so this is a
//! deterministic 5×7 bitmap, the same placeholder discipline as the `Font`
//! metrics). The Nokia `DirectGraphics` manipulation blits — the MIRROR family
//! ([`Graphics::draw_image_flipped`], `FLIP_HORIZONTAL`/`FLIP_VERTICAL`/
//! `ROTATE_180`) and the TRANSPOSING rotations ([`Graphics::draw_image_transposed`],
//! `ROTATE_90`/`ROTATE_270` and their `FLIP_VERTICAL` composites) — are pinned
//! against the `c.a`/`c.c`/`c.d` bytecode transform switches (the destination
//! anchor and source read order are resolved from the reference offset math, never
//! guessed; see the sprite/tile/model callers). The remaining `DirectGraphics`
//! pixel-format operations and `drawRegion` stay reference-gated — see `direct.rs`.

use crate::font::Font;
use gothic_canvas::{source_over, Image};

// MIDP anchor constants (javax.microedition.lcdui.Graphics).
pub const HCENTER: i32 = 1;
pub const VCENTER: i32 = 2;
pub const LEFT: i32 = 4;
pub const RIGHT: i32 = 8;
pub const TOP: i32 = 16;
pub const BOTTOM: i32 = 32;
/// The text vertical anchor `BASELINE` (valid for `drawString`, not images).
pub const BASELINE: i32 = 64;
/// The MIDP default anchor for `drawImage(img, x, y, 0)` callers that pass
/// `TOP | LEFT`.
pub const TOP_LEFT: i32 = TOP | LEFT;

/// A drawing context targeting one mutable image.
pub struct Graphics<'a> {
    target: &'a mut Image,
    color: u32, // 0xFFRRGGBB (opaque)
    tx: i32,
    ty: i32,
    clip: Rect,
    font: Font,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Rect {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

impl Rect {
    fn intersect(self, other: Rect) -> Rect {
        let x0 = self.x.max(other.x);
        let y0 = self.y.max(other.y);
        let x1 = (self.x + self.w).min(other.x + other.w);
        let y1 = (self.y + self.h).min(other.y + other.h);
        Rect {
            x: x0,
            y: y0,
            w: (x1 - x0).max(0),
            h: (y1 - y0).max(0),
        }
    }
    fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }
}

impl<'a> Graphics<'a> {
    /// A fresh context over `target`: opaque black, no translation, clip = full
    /// image (the MIDP defaults).
    pub fn new(target: &'a mut Image) -> Self {
        let clip = Rect {
            x: 0,
            y: 0,
            w: target.width(),
            h: target.height(),
        };
        Self {
            target,
            color: 0xFF00_0000,
            tx: 0,
            ty: 0,
            clip,
            font: Font::get_default_font(),
        }
    }

    /// `setFont(Font)` — the current font used for `drawString` positioning and
    /// any `Font`-relative metrics. The game sets one of its three `HG` fonts
    /// before drawing chrome text.
    pub fn set_font(&mut self, font: Font) {
        self.font = font;
    }

    /// `getFont()` — the current font.
    pub fn font(&self) -> Font {
        self.font
    }

    /// `setColor(int rgb)` — the low 24 bits are RGB; drawing is opaque.
    pub fn set_color(&mut self, rgb: i32) {
        self.color = 0xFF00_0000 | (rgb as u32 & 0x00FF_FFFF);
    }

    /// `setColor(r, g, b)`.
    pub fn set_color_rgb(&mut self, r: i32, g: i32, b: i32) {
        self.color = 0xFF00_0000
            | (((r & 0xFF) as u32) << 16)
            | (((g & 0xFF) as u32) << 8)
            | ((b & 0xFF) as u32);
    }

    pub fn color(&self) -> u32 {
        self.color
    }

    /// `getColor()` — the current color as the MIDP `0x00RRGGBB` int (the low 24
    /// bits), matching what `setColor(int)` consumes. Used by the text draw to
    /// save/restore the color around a shadow pass.
    pub fn get_color(&self) -> i32 {
        (self.color & 0x00FF_FFFF) as i32
    }

    /// `translate(dx, dy)` — cumulative, like MIDP.
    pub fn translate(&mut self, dx: i32, dy: i32) {
        self.tx += dx;
        self.ty += dy;
    }

    pub fn translate_x(&self) -> i32 {
        self.tx
    }

    pub fn translate_y(&self) -> i32 {
        self.ty
    }

    /// `setClip(x, y, w, h)` — coordinates are in the translated space and the
    /// new clip replaces the old (MIDP sets, it does not intersect).
    pub fn set_clip(&mut self, x: i32, y: i32, w: i32, h: i32) {
        let full = Rect {
            x: 0,
            y: 0,
            w: self.target.width(),
            h: self.target.height(),
        };
        self.clip = Rect {
            x: x + self.tx,
            y: y + self.ty,
            w,
            h,
        }
        .intersect(full);
    }

    /// `clipRect(x, y, w, h)` — intersect the current clip with the rectangle.
    pub fn clip_rect(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.clip = self.clip.intersect(Rect {
            x: x + self.tx,
            y: y + self.ty,
            w,
            h,
        });
    }

    /// `getClipX()` — the clip's left edge in the current (translated) coordinate
    /// system (MIDP returns user-space; the stored clip is target-space).
    pub fn clip_x(&self) -> i32 {
        self.clip.x - self.tx
    }

    /// `getClipY()` — the clip's top edge in user space.
    pub fn clip_y(&self) -> i32 {
        self.clip.y - self.ty
    }

    /// `getClipWidth()`.
    pub fn clip_width(&self) -> i32 {
        self.clip.w
    }

    /// `getClipHeight()`.
    pub fn clip_height(&self) -> i32 {
        self.clip.h
    }

    /// `drawRect(x, y, w, h)` — the 1px outline of a `w+1 × h+1` rectangle (MIDP's
    /// inclusive-edge convention: the far edges sit at `x+w` / `y+h`), current
    /// opaque color, clipped. A negative width or height draws nothing.
    pub fn draw_rect(&mut self, x: i32, y: i32, w: i32, h: i32) {
        if w < 0 || h < 0 {
            return;
        }
        self.draw_line(x, y, x + w, y); // top
        self.draw_line(x, y + h, x + w, y + h); // bottom
        self.draw_line(x, y, x, y + h); // left
        self.draw_line(x + w, y, x + w, y + h); // right
    }

    /// `fillRect(x, y, w, h)` with the current (opaque) color.
    pub fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32) {
        let r = Rect {
            x: x + self.tx,
            y: y + self.ty,
            w,
            h,
        }
        .intersect(self.clip);
        for py in r.y..r.y + r.h {
            for px in r.x..r.x + r.w {
                self.target.set(px, py, self.color);
            }
        }
    }

    /// `drawLine(x1, y1, x2, y2)` (Bresenham), current opaque color, clipped.
    pub fn draw_line(&mut self, x1: i32, y1: i32, x2: i32, y2: i32) {
        let (mut x, mut y) = (x1 + self.tx, y1 + self.ty);
        let (ex, ey) = (x2 + self.tx, y2 + self.ty);
        let dx = (ex - x).abs();
        let dy = -(ey - y).abs();
        let sx = if x < ex { 1 } else { -1 };
        let sy = if y < ey { 1 } else { -1 };
        let mut err = dx + dy;
        loop {
            if self.clip.contains(x, y) {
                self.target.set(x, y, self.color);
            }
            if x == ex && y == ey {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x += sx;
            }
            if e2 <= dx {
                err += dx;
                y += sy;
            }
        }
    }

    /// `drawImage(img, x, y, anchor)` — resolves the anchor to a top-left
    /// position, then source-over blits the image (honoring per-pixel alpha),
    /// clipped. Anchors combine H{LEFT,CENTER,RIGHT} and V{TOP,CENTER,BOTTOM}.
    pub fn draw_image(&mut self, img: &Image, x: i32, y: i32, anchor: i32) {
        let (tlx, tly) = anchor_top_left(x, y, img.width(), img.height(), anchor);
        let region = Rect {
            x: 0,
            y: 0,
            w: img.width(),
            h: img.height(),
        };
        self.blit(img, tlx + self.tx, tly + self.ty, region);
    }

    /// `DirectGraphics.drawImage(img, x, y, anchor, manipulation)` for the pure
    /// MIRROR manipulations — `FLIP_HORIZONTAL` (0x2000), the vertical mirror
    /// `FLIP_HORIZONTAL | ROTATE_180` (0x2000 | 180 = 8372), and their
    /// composition `ROTATE_180` (180 = both). A pure flip leaves the bounding
    /// box `w×h` unchanged, so the anchor resolves exactly as
    /// [`Graphics::draw_image`]; only the source read order reverses (R8: the
    /// mirror reads the source columns/rows from the far end). The transposing
    /// manipulations (`ROTATE_90` / `ROTATE_270`, which swap `w↔h`) go through
    /// [`Graphics::draw_image_transposed`] instead.
    pub fn draw_image_flipped(
        &mut self,
        img: &Image,
        x: i32,
        y: i32,
        anchor: i32,
        flip_h: bool,
        flip_v: bool,
    ) {
        let (tlx, tly) = anchor_top_left(x, y, img.width(), img.height(), anchor);
        let region = Rect {
            x: 0,
            y: 0,
            w: img.width(),
            h: img.height(),
        };
        self.blit_transformed(img, tlx + self.tx, tly + self.ty, region, flip_h, flip_v);
    }

    /// `DirectGraphics.drawImage(img, x, y, anchor, manipulation)` for the four
    /// TRANSPOSING manipulations — the two rotations `ROTATE_90` (90) /
    /// `ROTATE_270` (270) and their `FLIP_VERTICAL` composites `16474`
    /// (`FLIP_VERTICAL | ROTATE_90`) / `16654` (`FLIP_VERTICAL | ROTATE_270`). A
    /// transpose swaps the source axes, so the transformed image's bounding box is
    /// `h×w` (width = the source height, height = the source width); the anchor
    /// therefore resolves against the SWAPPED dimensions. `rev_u` reverses the
    /// transposed COLUMN axis (which reads from the source rows) and `rev_v` the
    /// transposed ROW axis (which reads from the source columns) — the pair
    /// selects which of the four transposing symmetries this is. Every caller
    /// passes `TOP | LEFT` (anchor 20), so the swap is transparent for them, but
    /// the resolution is done against the true transformed box for correctness.
    ///
    /// The `(rev_u, rev_v)` encoding is PINNED from the `c.a`/`c.c`/`c.a(III)`
    /// bytecode: for each rotation case the reference computes a `drawImage`
    /// destination offset (`n30`/`n31`, etc.) and a swapped clip rectangle; the
    /// only source→destination map that lands the frame inside that clip is the
    /// one selected here (derived, not guessed — see the `draw_sprite` switch).
    pub fn draw_image_transposed(
        &mut self,
        img: &Image,
        x: i32,
        y: i32,
        anchor: i32,
        rev_u: bool,
        rev_v: bool,
    ) {
        // The transposed bounding box is (source-height) wide by (source-width)
        // tall; resolve the anchor against it (TOP|LEFT lands at (x, y)).
        let (tlx, tly) = anchor_top_left(x, y, img.height(), img.width(), anchor);
        let region = Rect {
            x: 0,
            y: 0,
            w: img.width(),
            h: img.height(),
        };
        self.blit_transposed(img, tlx + self.tx, tly + self.ty, region, rev_u, rev_v);
    }

    /// `drawString(str, x, y, anchor)` — resolve the pen origin from the current
    /// font's metrics and the MIDP text anchor, translate it, and paint the
    /// string's glyphs in the current color, clipped.
    ///
    /// **Glyphs come from the built-in substitute face** ([`crate::font_glyphs`]).
    /// The MIDP system font's glyph bitmaps are device-ROM and unrecoverable, so
    /// `Font` models only the metrics (a documented placeholder); rather than
    /// leaving text invisible, this paints a deterministic 5×7 bitmap so a
    /// localized string renders as a readable glyph run. Each char advances by
    /// `Font::char_width` (keeping the pen consistent with `stringWidth`); a code
    /// point outside printable ASCII is **skipped** — its cell stays blank, no
    /// guessed pixels (R10/R11). The TOP-anchored cell top sits at the pen `y`.
    /// Returns the resolved top-left pen origin in translated target space (the
    /// load-bearing position, unchanged from before).
    pub fn draw_string(&mut self, s: &str, x: i32, y: i32, anchor: i32) -> (i32, i32) {
        let (ox, oy) = string_anchor_origin(x, y, s, self.font, anchor);
        let origin = (ox + self.tx, oy + self.ty);
        let pen_y = oy + self.ty; // TOP anchor: the cell top sits at the pen y
        let mut pen_x = ox + self.tx;
        for ch in s.chars() {
            if let Some(cell) = crate::font_glyphs::glyph(ch) {
                self.blit_glyph(cell, pen_x, pen_y);
            }
            // Advance for EVERY char (mapped or skipped) so the pen matches
            // `Font::string_width` = Σ `char_width`.
            pen_x += self.font.char_width(ch);
        }
        origin
    }

    /// Paint one glyph cell's foreground pixels (current opaque color) at
    /// target-space top-left (`gx`, `gy`), clipped to the current clip and the
    /// target bounds.
    fn blit_glyph(&mut self, cell: &[u8; 7], gx: i32, gy: i32) {
        for row in 0..crate::font_glyphs::GLYPH_H {
            let py = gy + row;
            if py < self.clip.y || py >= self.clip.y + self.clip.h {
                continue;
            }
            for col in 0..crate::font_glyphs::GLYPH_W {
                if !crate::font_glyphs::glyph_pixel(cell, col, row) {
                    continue;
                }
                let px = gx + col;
                if px < self.clip.x || px >= self.clip.x + self.clip.w {
                    continue;
                }
                self.target.set(px, py, self.color);
            }
        }
    }

    /// Internal source-over blit of a source sub-rectangle to target-space
    /// (`dx`, `dy`), clipped to the current clip and both images' bounds. The
    /// identity (un-mirrored) case; [`Graphics::blit_transformed`] owns the
    /// pixel loop.
    fn blit(&mut self, src: &Image, dx: i32, dy: i32, region: Rect) {
        self.blit_transformed(src, dx, dy, region, false, false);
    }

    /// The shared 2D blit primitive: source-over a source sub-rectangle to
    /// target-space (`dx`, `dy`), reading the source columns (`flip_h`) and/or
    /// rows (`flip_v`) in REVERSE to mirror the sprite. Clipped to the current
    /// clip and both images' bounds. One owner reused by `drawImage` and the
    /// `DirectGraphics` mirror manipulations, so native and WASM share it (R14).
    fn blit_transformed(
        &mut self,
        src: &Image,
        dx: i32,
        dy: i32,
        region: Rect,
        flip_h: bool,
        flip_v: bool,
    ) {
        for row in 0..region.h {
            let ty = dy + row;
            if ty < self.clip.y || ty >= self.clip.y + self.clip.h {
                continue;
            }
            // A vertical mirror reads the source row from the far end (R8).
            let src_row = if flip_v { region.h - 1 - row } else { row };
            for col in 0..region.w {
                let tx = dx + col;
                if tx < self.clip.x || tx >= self.clip.x + self.clip.w {
                    continue;
                }
                // A horizontal mirror reads the source column from the far end.
                let src_col = if flip_h { region.w - 1 - col } else { col };
                if let Some(px) = src.get(region.x + src_col, region.y + src_row) {
                    let idx = (ty * self.target.width() + tx) as usize;
                    let cur = self.target.pixels()[idx];
                    self.target.pixels_mut()[idx] = source_over(px, cur);
                }
            }
        }
    }

    /// The shared 2D TRANSPOSE blit primitive: source-over the source region to
    /// target-space (`dx`, `dy`) with the axes SWAPPED, so a `w×h` source paints
    /// an `h×w` region. The transformed column index `u` (target x offset) reads
    /// the source ROW `rev_u ? h-1-u : u`, and the transformed row index `v`
    /// (target y offset) reads the source COLUMN `rev_v ? w-1-v : v` — i.e.
    /// `T[u][v] = src[a_x][a_y]` with `a_x = (rev_v ? w-1-v : v)` and
    /// `a_y = (rev_u ? h-1-u : u)`. The `(rev_u, rev_v)` flags pick the rotation:
    /// `(f,f)` = pure transpose (`16474`), `(t,f)` = `ROTATE_270`, `(f,t)` =
    /// `ROTATE_90`, `(t,t)` = `16654`. Clipped to the current clip and both
    /// images' bounds. One owner reused by [`Graphics::draw_image_transposed`], so
    /// native and WASM share it (R14). The far-end reads mirror the discipline of
    /// [`Graphics::blit_transformed`] (R8: the reversal is over the full source
    /// extent, exactly as the reference's `w-1-` / `h-1-` offset math).
    fn blit_transposed(
        &mut self,
        src: &Image,
        dx: i32,
        dy: i32,
        region: Rect,
        rev_u: bool,
        rev_v: bool,
    ) {
        // T is region.h wide (source rows) and region.w tall (source columns).
        for u in 0..region.h {
            let tx = dx + u;
            if tx < self.clip.x || tx >= self.clip.x + self.clip.w {
                continue;
            }
            let a_y = if rev_u { region.h - 1 - u } else { u };
            for v in 0..region.w {
                let ty = dy + v;
                if ty < self.clip.y || ty >= self.clip.y + self.clip.h {
                    continue;
                }
                let a_x = if rev_v { region.w - 1 - v } else { v };
                if let Some(px) = src.get(region.x + a_x, region.y + a_y) {
                    let idx = (ty * self.target.width() + tx) as usize;
                    let cur = self.target.pixels()[idx];
                    self.target.pixels_mut()[idx] = source_over(px, cur);
                }
            }
        }
    }
}

/// Resolve a MIDP anchor to the image's top-left draw position.
pub fn anchor_top_left(x: i32, y: i32, w: i32, h: i32, anchor: i32) -> (i32, i32) {
    let ax = if anchor & RIGHT != 0 {
        x - w
    } else if anchor & HCENTER != 0 {
        x - w / 2
    } else {
        x // LEFT (or unspecified defaults to left)
    };
    let ay = if anchor & BOTTOM != 0 {
        y - h
    } else if anchor & VCENTER != 0 {
        y - h / 2
    } else {
        y // TOP
    };
    (ax, ay)
}

/// Resolve a MIDP `drawString` anchor to the text's top-left pen origin, using
/// the font's metrics. Horizontal: `LEFT` (default) / `HCENTER` / `RIGHT` over
/// `stringWidth`. Vertical: `TOP` (default) / `BASELINE` (subtract the baseline
/// position) / `BOTTOM` (subtract the height). The game passes `TOP|LEFT` (20),
/// `TOP|HCENTER` (17), and `TOP|RIGHT` (24).
pub fn string_anchor_origin(x: i32, y: i32, s: &str, font: Font, anchor: i32) -> (i32, i32) {
    let w = font.string_width(s);
    let ax = if anchor & RIGHT != 0 {
        x - w
    } else if anchor & HCENTER != 0 {
        x - w / 2
    } else {
        x // LEFT
    };
    let ay = if anchor & BOTTOM != 0 {
        y - font.get_height()
    } else if anchor & BASELINE != 0 {
        y - font.get_baseline_position()
    } else {
        y // TOP
    };
    (ax, ay)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fill_rect_respects_translate_and_clip() {
        let mut img = Image::create_mutable(6, 6);
        let mut g = Graphics::new(&mut img);
        g.set_color(0x00FF_0000); // red
        g.translate(1, 1);
        g.set_clip(0, 0, 3, 3); // clip 3x3 at (1,1) in target space
        g.fill_rect(0, 0, 10, 10); // huge, gets clipped
        assert_eq!(img.get(1, 1), Some(0xFFFF_0000));
        assert_eq!(img.get(3, 3), Some(0xFFFF_0000));
        assert_eq!(img.get(4, 4), Some(0xFFFF_FFFF)); // outside clip stays white
        assert_eq!(img.get(0, 0), Some(0xFFFF_FFFF)); // before translate origin
    }

    #[test]
    fn anchors_resolve_center_and_corners() {
        assert_eq!(anchor_top_left(10, 10, 4, 4, TOP_LEFT), (10, 10));
        assert_eq!(anchor_top_left(10, 10, 4, 4, RIGHT | BOTTOM), (6, 6));
        assert_eq!(anchor_top_left(10, 10, 4, 4, HCENTER | VCENTER), (8, 8));
    }

    #[test]
    fn draw_image_blits_with_alpha() {
        let mut img = Image::create_mutable(4, 4); // opaque white
                                                   // 2x2 source: opaque blue top-left, transparent elsewhere.
        let src = Image::from_argb(
            2,
            2,
            vec![0xFF00_00FF, 0x0000_0000, 0x0000_0000, 0x0000_0000],
        );
        let mut g = Graphics::new(&mut img);
        g.draw_image(&src, 1, 1, TOP_LEFT);
        assert_eq!(img.get(1, 1), Some(0xFF00_00FF)); // opaque blue landed
        assert_eq!(img.get(2, 1), Some(0xFFFF_FFFF)); // transparent left white
    }

    #[test]
    fn set_font_is_the_current_font_and_default_is_default_font() {
        let mut img = Image::create_mutable(4, 4);
        let mut g = Graphics::new(&mut img);
        assert_eq!(g.font(), Font::get_default_font());
        let f = Font::get_font(
            crate::font::FACE_PROPORTIONAL,
            crate::font::STYLE_BOLD,
            crate::font::SIZE_LARGE,
        )
        .unwrap();
        g.set_font(f);
        assert_eq!(g.font(), f);
    }

    #[test]
    fn draw_string_resolves_the_anchor_origin_and_honors_translate() {
        let mut img = Image::create_mutable(64, 64);
        let mut g = Graphics::new(&mut img);
        let f = Font::get_font(
            crate::font::FACE_MONOSPACE,
            crate::font::STYLE_PLAIN,
            crate::font::SIZE_MEDIUM,
        )
        .unwrap();
        g.set_font(f);
        let s = "ABCD"; // width = 4 * 6 = 24 at medium advance
                        // TOP|LEFT (20): origin is (x, y) plus translate.
        assert_eq!(g.draw_string(s, 10, 5, TOP | LEFT), (10, 5));
        // TOP|HCENTER (17): x shifts left by half the width.
        assert_eq!(g.draw_string(s, 30, 5, TOP | HCENTER), (30 - 12, 5));
        // TOP|RIGHT (24): x shifts left by the full width.
        assert_eq!(g.draw_string(s, 30, 5, TOP | RIGHT), (30 - 24, 5));
        // Translation is applied to the returned target-space origin.
        g.translate(3, 7);
        assert_eq!(g.draw_string(s, 10, 5, TOP | LEFT), (13, 12));
    }

    /// Count pixels equal to `argb` in the whole image.
    fn count_color(img: &Image, argb: u32) -> usize {
        let mut n = 0;
        for y in 0..img.height() {
            for x in 0..img.width() {
                if img.get(x, y) == Some(argb) {
                    n += 1;
                }
            }
        }
        n
    }

    #[test]
    fn draw_string_paints_glyph_foreground_and_a_blank_control_paints_none() {
        let font = Font::get_font(
            crate::font::FACE_PROPORTIONAL,
            crate::font::STYLE_PLAIN,
            crate::font::SIZE_MEDIUM,
        )
        .unwrap();
        let red = 0xFFFF_0000u32;

        // A real string paints foreground glyph pixels.
        let mut img = Image::create_mutable(64, 16);
        {
            let mut g = Graphics::new(&mut img);
            g.set_font(font);
            g.set_color(0x00FF_0000);
            g.draw_string("Hi", 2, 2, TOP | LEFT);
        }
        let ink = count_color(&img, red);
        assert!(ink > 0, "the string should paint red glyph pixels");

        // R3 control: a blank (spaces-only) string of the same length paints NO
        // foreground — proving the ink above is the glyphs, not the background.
        let mut blank = Image::create_mutable(64, 16);
        {
            let mut g = Graphics::new(&mut blank);
            g.set_font(font);
            g.set_color(0x00FF_0000);
            g.draw_string("  ", 2, 2, TOP | LEFT);
        }
        assert_eq!(count_color(&blank, red), 0, "spaces must paint no ink");
    }

    #[test]
    fn draw_string_skips_unmapped_glyphs_but_keeps_the_pen_advancing() {
        // A string of only unmapped code points paints nothing (R11 — skip, no
        // guessed pixels) yet still resolves the same pen origin and advance.
        let font = Font::get_font(
            crate::font::FACE_SYSTEM,
            crate::font::STYLE_PLAIN,
            crate::font::SIZE_MEDIUM,
        )
        .unwrap();
        let mut img = Image::create_mutable(64, 16);
        let origin;
        {
            let mut g = Graphics::new(&mut img);
            g.set_font(font);
            g.set_color(0x0000_00FF);
            origin = g.draw_string("é�ы", 0, 0, TOP | LEFT);
        }
        assert_eq!(origin, (0, 0));
        assert_eq!(count_color(&img, 0xFF00_00FF), 0, "unmapped glyphs skip");
    }

    #[test]
    fn draw_string_glyphs_are_clipped() {
        // A clip narrower than the text cuts off the ink beyond it.
        let font = Font::get_font(
            crate::font::FACE_PROPORTIONAL,
            crate::font::STYLE_PLAIN,
            crate::font::SIZE_MEDIUM,
        )
        .unwrap();
        let mut img = Image::create_mutable(64, 16);
        {
            let mut g = Graphics::new(&mut img);
            g.set_font(font);
            g.set_color(0x0000_0000);
            g.set_clip(0, 0, 3, 16); // only the first ~half glyph
            g.draw_string("MMMM", 0, 2, TOP | LEFT);
        }
        // No ink beyond x >= 3.
        for y in 0..img.height() {
            for x in 3..img.width() {
                assert_ne!(img.get(x, y), Some(0xFF00_0000), "ink escaped the clip");
            }
        }
    }

    #[test]
    fn string_anchor_origin_vertical_modes() {
        let f = Font::get_font(
            crate::font::FACE_SYSTEM,
            crate::font::STYLE_PLAIN,
            crate::font::SIZE_MEDIUM,
        )
        .unwrap();
        // BASELINE subtracts the baseline position; BOTTOM subtracts the height.
        assert_eq!(string_anchor_origin(0, 20, "x", f, LEFT | TOP), (0, 20));
        assert_eq!(
            string_anchor_origin(0, 20, "x", f, LEFT | BASELINE),
            (0, 20 - f.get_baseline_position())
        );
        assert_eq!(
            string_anchor_origin(0, 20, "x", f, LEFT | BOTTOM),
            (0, 20 - f.get_height())
        );
    }

    #[test]
    fn draw_line_is_clipped() {
        let mut img = Image::create_mutable(5, 5);
        let mut g = Graphics::new(&mut img);
        g.set_color(0x0000_0000);
        g.set_clip(0, 0, 3, 5);
        g.draw_line(0, 0, 4, 0); // horizontal, clipped at x<3
        assert_eq!(img.get(0, 0), Some(0xFF00_0000));
        assert_eq!(img.get(2, 0), Some(0xFF00_0000));
        assert_eq!(img.get(3, 0), Some(0xFFFF_FFFF)); // clipped out
    }
}
