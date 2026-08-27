//! `javax.microedition.lcdui.Image` factory paths that turn ENCODED bytes into
//! pixels: `createImage(byte[])` and `createImage(byte[], int, int)`.
//!
//! The neutral [`gothic_canvas::Image`] owns the ARGB buffer and stays
//! codec-free, so the mutable/from-pixels constructors (`createImage(w, h)`,
//! `from_argb`) live there and are re-exported by [`crate`]. The PNG *decode*
//! belongs to the device runtime: the game calls `Image.createImage` with a
//! packed byte buffer read from `/i` (or a `/0NN.png` resource) and expects the
//! MIDP contract — an immutable image, or an exception on malformed data.
//!
//! Decoding matches the production importer (`gothic-content::decode`) exactly:
//! `EXPAND | STRIP_16` folds the corpus's paletted 1/2/4/8-bit PNGs (some with a
//! `tRNS` chunk) into straight 8-bit channels, packed `0xAARRGGBB`. Malformed or
//! unsupported input returns a typed [`JavaError`] — never a panic (rulebook
//! R10): MIDP throws `IllegalArgumentException` when the bytes are not a decodable
//! image, and `ArrayIndexOutOfBoundsException` when the region bounds are invalid.

use gothic_canvas::Image;
use gothic_jvm::JavaError;
use png::{ColorType, Transformations};

/// `Image.createImage(byte[] imageData)` — decode a whole PNG byte array into an
/// immutable ARGB [`Image`]. The bytes are the game's Java `byte[]` (signed),
/// reinterpreted to the unsigned octets a PNG stream is. Malformed/unsupported
/// input → `IllegalArgumentException` (MIDP's contract), never a panic.
pub fn create_image(image_data: &[i8]) -> Result<Image, JavaError> {
    // Java `byte` is the same octet as `u8`; only the interpretation differs.
    let bytes: Vec<u8> = image_data.iter().map(|&b| b as u8).collect();
    decode_png(&bytes)
}

/// `Image.createImage(byte[] imageData, int imageOffset, int imageLength)` — the
/// overload the sprite loader uses (`Image.createImage(f181g, 0, f180E)`): decode
/// the `[offset, offset+length)` slice of the buffer. Bounds are checked with
/// Java's semantics — a negative offset/length or a slice past the end throws
/// `ArrayIndexOutOfBoundsException` (MIDP), reported here as a typed error.
pub fn create_image_region(
    image_data: &[i8],
    image_offset: i32,
    image_length: i32,
) -> Result<Image, JavaError> {
    let len = image_data.len() as i64;
    let off = image_offset as i64;
    let n = image_length as i64;
    // MIDP: negative offset/length or offset+length past the array is an AIOOBE.
    if image_offset < 0 || image_length < 0 || off + n > len {
        return Err(JavaError::ArrayIndexOutOfBounds {
            index: if image_offset < 0 {
                image_offset
            } else {
                image_offset.wrapping_add(image_length)
            },
            length: image_data.len() as i32,
        });
    }
    let start = image_offset as usize;
    let end = start + image_length as usize;
    let bytes: Vec<u8> = image_data[start..end].iter().map(|&b| b as u8).collect();
    decode_png(&bytes)
}

/// Decode PNG bytes into an ARGB [`Image`], folding paletted/low-bit-depth/`tRNS`
/// input to 8-bit channels (`EXPAND | STRIP_16`) exactly as `gothic-content`. Any
/// decode failure or unsupported shape → `IllegalArgumentException` (the MIDP
/// contract for un-decodable image data), never a panic.
fn decode_png(bytes: &[u8]) -> Result<Image, JavaError> {
    let mut decoder = png::Decoder::new(bytes);
    decoder.set_transformations(Transformations::EXPAND | Transformations::STRIP_16);

    let mut reader = decoder
        .read_info()
        .map_err(|_| JavaError::IllegalArgument("createImage: not a decodable PNG (header)"))?;
    let mut buf = vec![0u8; reader.output_buffer_size()];
    let info = reader
        .next_frame(&mut buf)
        .map_err(|_| JavaError::IllegalArgument("createImage: not a decodable PNG (frame)"))?;
    let data = &buf[..info.buffer_size()];

    let (w, h) = (info.width, info.height);
    if w == 0 || h == 0 {
        return Err(JavaError::IllegalArgument(
            "createImage: degenerate 0-size image",
        ));
    }
    // MIDP `Image` addresses pixels with `i32`; refuse anything that would not fit
    // rather than wrapping into a negative dimension.
    let px = (w as usize)
        .checked_mul(h as usize)
        .filter(|&n| n <= i32::MAX as usize && w <= i32::MAX as u32 && h <= i32::MAX as u32)
        .ok_or(JavaError::IllegalArgument(
            "createImage: image too large for i32",
        ))?;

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
        // EXPAND removes the paletted type; refuse rather than emit wrong pixels.
        ColorType::Indexed => {
            return Err(JavaError::IllegalArgument(
                "createImage: paletted PNG not expanded",
            ))
        }
    }

    if argb.len() != px {
        return Err(JavaError::IllegalArgument(
            "createImage: decoded pixel count mismatch",
        ));
    }
    // `w`/`h` fit `i32` and `argb.len() == w*h`, so `from_argb` cannot panic here.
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

    /// Encode a tiny PNG in-test (authored bytes, never game data). `png`'s own
    /// encoder guarantees a decodable blob.
    fn rgba_png(w: u32, h: u32, rgba: &[u8]) -> Vec<i8> {
        let mut out = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut out, w, h);
            enc.set_color(ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            let mut writer = enc.write_header().unwrap();
            writer.write_image_data(rgba).unwrap();
        }
        out.into_iter().map(|b| b as i8).collect()
    }

    #[test]
    fn create_image_decodes_rgba_into_argb() {
        // 2x1: opaque red, half-alpha green.
        let png = rgba_png(2, 1, &[255, 0, 0, 255, 0, 255, 0, 128]);
        let img = create_image(&png).unwrap();
        assert_eq!((img.width(), img.height()), (2, 1));
        assert!(!img.is_mutable(), "a decoded image is immutable");
        assert_eq!(img.get(0, 0), Some(0xFFFF_0000));
        assert_eq!(img.get(1, 0), Some(0x8000_FF00));
    }

    #[test]
    fn create_image_decodes_paletted_with_trns_via_expand() {
        // The real corpus shape: an indexed PNG with a tRNS chunk. EXPAND must
        // turn it into RGBA before packing (mirrors gothic-content::decode).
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
        let bytes: Vec<i8> = out.into_iter().map(|b| b as i8).collect();
        let img = create_image(&bytes).unwrap();
        assert_eq!((img.width(), img.height()), (2, 2));
        assert_eq!(img.get(0, 0), Some(0x00FF_0000)); // transparent red
        assert_eq!(img.get(1, 0), Some(0xFF00_00FF)); // opaque blue
    }

    #[test]
    fn create_image_rejects_non_png_without_panicking() {
        // R10: malformed input is a typed IllegalArgumentException, never a panic.
        let bytes: Vec<i8> = b"definitely not a png".iter().map(|&b| b as i8).collect();
        assert_eq!(
            create_image(&bytes),
            Err(JavaError::IllegalArgument(
                "createImage: not a decodable PNG (header)"
            ))
        );
    }

    #[test]
    fn create_image_region_decodes_an_embedded_slice() {
        // The sprite loader passes a buffer whose PNG is a prefix of a longer
        // allocation: createImage(buf, 0, realLength) must decode only [0, len).
        let png = rgba_png(1, 1, &[10, 20, 30, 255]);
        let real_len = png.len() as i32;
        let mut padded = png.clone();
        padded.extend(std::iter::repeat(0i8).take(37)); // trailing garbage
        let img = create_image_region(&padded, 0, real_len).unwrap();
        assert_eq!((img.width(), img.height()), (1, 1));
        assert_eq!(img.get(0, 0), Some(0xFF0A_141E));
    }

    #[test]
    fn create_image_region_offset_slice_matches_whole() {
        // A non-zero offset: the PNG sits after a header the loader skips.
        let png = rgba_png(1, 1, &[9, 8, 7, 255]);
        let mut buf: Vec<i8> = vec![-1, -2, -3, -4]; // 4-byte lead-in
        let off = buf.len() as i32;
        let n = png.len() as i32;
        buf.extend_from_slice(&png);
        let img = create_image_region(&buf, off, n).unwrap();
        assert_eq!(img.get(0, 0), Some(0xFF09_0807));
    }

    #[test]
    fn create_image_region_rejects_out_of_range_bounds() {
        // R10: invalid region bounds are AIOOBE, never a slice panic. Controls:
        // negative offset, negative length, and a length past the end.
        let png = rgba_png(1, 1, &[0, 0, 0, 255]);
        assert!(matches!(
            create_image_region(&png, -1, 4),
            Err(JavaError::ArrayIndexOutOfBounds { .. })
        ));
        assert!(matches!(
            create_image_region(&png, 0, -1),
            Err(JavaError::ArrayIndexOutOfBounds { .. })
        ));
        assert!(matches!(
            create_image_region(&png, 2, png.len() as i32),
            Err(JavaError::ArrayIndexOutOfBounds { .. })
        ));
    }
}
