//! PNG -> ARGB decode.
//!
//! Every sprite in the corpus is a paletted (colour-type 3) PNG at 1/2/4/8-bit
//! depth, some with a `tRNS` transparency chunk. `png`'s `EXPAND` transformation
//! turns those into 8-bit RGB (or RGBA when transparency is present) and
//! `STRIP_16` guards the odd 16-bit input; the result is packed into
//! [`gothic_canvas::Image`]'s `0xAARRGGBB` buffer. A malformed or unsupported PNG
//! returns `Err` (a message the caller wraps into a typed import error) rather
//! than panicking (rulebook: parsers reject bad input, never coerce).

use gothic_canvas::Image;
use png::{ColorType, Transformations};

/// Decode PNG bytes into an ARGB [`Image`]. Returns a human-readable reason on
/// any decode failure or unsupported shape.
pub fn png_to_image(bytes: &[u8]) -> Result<Image, String> {
    let mut decoder = png::Decoder::new(bytes);
    // Expand palette/low-bit-depth/tRNS to straight 8-bit channels, and fold any
    // 16-bit sample down to 8-bit, so the frame is always one of the four 8-bit
    // colour types handled below.
    decoder.set_transformations(Transformations::EXPAND | Transformations::STRIP_16);

    let mut reader = decoder
        .read_info()
        .map_err(|e| format!("png header: {e}"))?;
    let mut buf = vec![0u8; reader.output_buffer_size()];
    let info = reader
        .next_frame(&mut buf)
        .map_err(|e| format!("png frame: {e}"))?;
    let data = &buf[..info.buffer_size()];

    let (w, h) = (info.width, info.height);
    if w == 0 || h == 0 {
        return Err(format!("degenerate {w}x{h} image"));
    }
    // MIDP `Image` addresses pixels with `i32`; refuse anything that would not
    // fit rather than wrapping into a negative dimension.
    let px = (w as usize)
        .checked_mul(h as usize)
        .filter(|&n| n <= i32::MAX as usize && w <= i32::MAX as u32 && h <= i32::MAX as u32)
        .ok_or_else(|| format!("{w}x{h} image too large"))?;

    let mut argb = Vec::with_capacity(px);
    match info.color_type {
        ColorType::Rgba => {
            for c in data.chunks_exact(4) {
                argb.push(pack(c[3], c[0], c[1], c[2]));
            }
        }
        ColorType::Rgb => {
            for c in data.chunks_exact(3) {
                argb.push(pack(0xFF, c[0], c[1], c[2]));
            }
        }
        ColorType::GrayscaleAlpha => {
            for c in data.chunks_exact(2) {
                argb.push(pack(c[1], c[0], c[0], c[0]));
            }
        }
        ColorType::Grayscale => {
            for &g in data {
                argb.push(pack(0xFF, g, g, g));
            }
        }
        // EXPAND removes the paletted type; if it somehow survives, refuse it
        // rather than emit wrong pixels.
        ColorType::Indexed => return Err("paletted PNG not expanded".into()),
    }

    if argb.len() != px {
        return Err(format!(
            "decoded {} pixels, expected {px} for {w}x{h}",
            argb.len()
        ));
    }
    // `w`/`h` are known to fit `i32` and `argb.len() == w*h`, so `from_argb`'s
    // internal invariant holds and it cannot panic here.
    Ok(Image::from_argb(w as i32, h as i32, argb))
}

/// Pack straight (non-premultiplied) 8-bit channels into `0xAARRGGBB`.
#[inline]
fn pack(a: u8, r: u8, g: u8, b: u8) -> u32 {
    ((a as u32) << 24) | ((r as u32) << 16) | ((g as u32) << 8) | (b as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Encode a tiny RGBA PNG in-test (rulebook R1: authored bytes, never game
    /// data). `png`'s own encoder guarantees a decodable blob.
    fn rgba_png(w: u32, h: u32, rgba: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut out, w, h);
            enc.set_color(ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            let mut writer = enc.write_header().unwrap();
            writer.write_image_data(rgba).unwrap();
        }
        out
    }

    #[test]
    fn decodes_rgba_into_argb() {
        // 2x1: opaque red, half-alpha green.
        let png = rgba_png(2, 1, &[255, 0, 0, 255, 0, 255, 0, 128]);
        let img = png_to_image(&png).unwrap();
        assert_eq!((img.width(), img.height()), (2, 1));
        assert_eq!(img.get(0, 0), Some(0xFFFF_0000));
        assert_eq!(img.get(1, 0), Some(0x8000_FF00));
    }

    #[test]
    fn decodes_paletted_png_via_expand() {
        // A 2x2 indexed PNG with a tRNS chunk exercises the real corpus shape:
        // EXPAND must turn it into RGBA before packing.
        let mut out = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut out, 2, 2);
            enc.set_color(ColorType::Indexed);
            enc.set_depth(png::BitDepth::Eight);
            enc.set_palette(vec![255, 0, 0, 0, 0, 255]); // idx0 red, idx1 blue
            enc.set_trns(vec![0x00, 0xFF]); // idx0 transparent, idx1 opaque
            let mut writer = enc.write_header().unwrap();
            writer.write_image_data(&[0, 1, 1, 0]).unwrap();
        }
        let img = png_to_image(&out).unwrap();
        assert_eq!((img.width(), img.height()), (2, 2));
        assert_eq!(img.get(0, 0), Some(0x00FF_0000)); // transparent red
        assert_eq!(img.get(1, 0), Some(0xFF00_00FF)); // opaque blue
    }

    #[test]
    fn rejects_non_png_bytes() {
        assert!(png_to_image(b"definitely not a png").is_err());
    }
}
