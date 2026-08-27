//! `java.io` byte streams the save/localization code serializes through:
//! `ByteArrayOutputStream` + `DataOutputStream` (write side) and
//! `ByteArrayInputStream` + `DataInputStream` (read side), plus the
//! `InputStream.read` surface `getResourceAsStream` exposes.
//!
//! Implementation #1 support: idiomatic Rust whose observable behavior matches
//! the `java.io` contracts the transliteration depends on. Java `byte` is signed,
//! so the buffers are `Vec<i8>` (rulebook: `byte[] -> Vec<i8>`); the wire order is
//! big-endian, exactly `DataOutput`/`DataInput`.
//!
//! R4 note: each Java pair (BAOS+DOS, BAIS+DIS) is ONE owner of its bytes here —
//! the `ByteSink`/`ByteSource` holds them; the Data* wrapper is a zero-state
//! marker on `Game` recording that the wrapper was constructed. Reads/writes go
//! to the single buffer, never a mirror.

use gothic_jvm::JavaError;

fn eof() -> JavaError {
    JavaError::Io("EOFException".to_string())
}

/// `ByteArrayOutputStream` written through a `DataOutputStream`.
#[derive(Debug, Default, Clone)]
pub struct ByteSink {
    pub buf: Vec<i8>,
}

impl ByteSink {
    pub fn new() -> Self {
        Self { buf: Vec::new() }
    }

    /// `ByteArrayOutputStream.reset()`.
    pub fn reset(&mut self) {
        self.buf.clear();
    }

    /// `DataOutputStream.writeShort(int)` — low 16 bits, big-endian.
    pub fn write_short(&mut self, v: i32) {
        self.buf.push((v >> 8) as i8);
        self.buf.push(v as i8);
    }

    /// `DataOutputStream.writeInt(int)` — 32 bits, big-endian.
    pub fn write_int(&mut self, v: i32) {
        self.buf.push((v >> 24) as i8);
        self.buf.push((v >> 16) as i8);
        self.buf.push((v >> 8) as i8);
        self.buf.push(v as i8);
    }

    /// `DataOutputStream.writeLong(long)` — 64 bits, big-endian.
    pub fn write_long(&mut self, v: i64) {
        for shift in (0..8).rev() {
            self.buf.push((v >> (shift * 8)) as i8);
        }
    }

    /// `ByteArrayOutputStream.toByteArray()`.
    pub fn to_byte_array(&self) -> Vec<i8> {
        self.buf.clone()
    }
}

/// A read cursor over a byte buffer — models `ByteArrayInputStream`, a
/// `DataInputStream` wrapping it, and the `InputStream` a resource is read
/// through (all three are cursors over the same bytes).
#[derive(Debug, Default, Clone)]
pub struct ByteSource {
    pub buf: Vec<i8>,
    pub pos: usize,
}

impl ByteSource {
    pub fn new(buf: Vec<i8>) -> Self {
        Self { buf, pos: 0 }
    }

    /// `InputStream.read()` — the next byte as `0..=255`, or `-1` at end.
    pub fn read_byte(&mut self) -> i32 {
        if self.pos >= self.buf.len() {
            return -1;
        }
        let b = self.buf[self.pos] as i32 & 0xFF;
        self.pos += 1;
        b
    }

    /// `InputStream.read(byte[] b, int off, int len)` — the number of bytes
    /// read into `b[off..off+len]`, or `-1` if already at end. Never reads past
    /// the buffer; a short read returns fewer than `len`.
    pub fn read(&mut self, b: &mut [i8], off: usize, len: usize) -> i32 {
        if len == 0 {
            return 0;
        }
        if self.pos >= self.buf.len() {
            return -1;
        }
        let n = len.min(self.buf.len() - self.pos);
        b[off..off + n].copy_from_slice(&self.buf[self.pos..self.pos + n]);
        self.pos += n;
        n as i32
    }

    /// `DataInputStream.readByte()` — the next byte as a **signed** `i8`; EOF
    /// throws `EOFException` (unlike `InputStream.read`, which returns -1). The
    /// caller widens to `i32` before arithmetic (R8).
    pub fn read_i8(&mut self) -> Result<i8, JavaError> {
        if self.pos >= self.buf.len() {
            return Err(eof());
        }
        let b = self.buf[self.pos];
        self.pos += 1;
        Ok(b)
    }

    /// `InputStream.skip(long n)` — advance up to `n` bytes, returning the number
    /// actually skipped (never past the end; a non-positive `n` skips nothing).
    pub fn skip(&mut self, n: i64) -> i64 {
        if n <= 0 {
            return 0;
        }
        let avail = (self.buf.len() - self.pos) as i64;
        let k = n.min(avail);
        self.pos += k as usize;
        k
    }

    /// `DataInputStream.readShort()` — big-endian signed 16-bit; EOF throws.
    pub fn read_short(&mut self) -> Result<i16, JavaError> {
        let hi = self.read_byte();
        let lo = self.read_byte();
        if hi < 0 || lo < 0 {
            return Err(eof());
        }
        Ok(((hi << 8) | lo) as i16)
    }

    /// `DataInputStream.readUnsignedShort()` — big-endian 16-bit as `0..=65535`.
    pub fn read_unsigned_short(&mut self) -> Result<i32, JavaError> {
        let hi = self.read_byte();
        let lo = self.read_byte();
        if hi < 0 || lo < 0 {
            return Err(eof());
        }
        Ok((hi << 8) | lo)
    }

    /// `DataInputStream.readInt()` — big-endian signed 32-bit; EOF throws.
    pub fn read_int(&mut self) -> Result<i32, JavaError> {
        let a = self.read_byte();
        let b = self.read_byte();
        let c = self.read_byte();
        let d = self.read_byte();
        if a < 0 || b < 0 || c < 0 || d < 0 {
            return Err(eof());
        }
        Ok((a << 24) | (b << 16) | (c << 8) | d)
    }

    /// `DataInputStream.readLong()` — big-endian signed 64-bit; a short buffer
    /// throws `EOFException` (the `readFully` semantics `readLong` builds on).
    /// Faithful to `java.io.DataInputStream`: the top byte is sign-extended
    /// (`(long)b[0] << 56`) and the low seven are `& 255` before OR-assembly, so
    /// every 64-bit pattern — including negative timestamps — round-trips.
    pub fn read_long(&mut self) -> Result<i64, JavaError> {
        let mut b = [0i8; 8];
        for slot in b.iter_mut() {
            *slot = self.read_i8()?; // EOF (readFully) -> EOFException
        }
        Ok(((b[0] as i64) << 56)
            | (((b[1] as i64) & 0xFF) << 48)
            | (((b[2] as i64) & 0xFF) << 40)
            | (((b[3] as i64) & 0xFF) << 32)
            | (((b[4] as i64) & 0xFF) << 24)
            | (((b[5] as i64) & 0xFF) << 16)
            | (((b[6] as i64) & 0xFF) << 8)
            | ((b[7] as i64) & 0xFF))
    }
}

/// `DataInputStream.readUTF()` — decode a length-prefixed **modified UTF-8**
/// string (the `.lng` flag-2 path routes through this). Modified UTF-8 differs
/// from standard UTF-8 in the NUL and supplementary-char encodings; for the BMP
/// text without embedded NUL that the corpus carries it coincides with standard
/// UTF-8, but the decoder is faithful to `DataInputStream` so it stays correct
/// off the happy path. A malformed sequence raises `UTFDataFormatException`
/// (modelled as `JavaError::Io`), which the caller's `catch` handles.
pub fn read_utf(bytes: &[i8]) -> Result<String, JavaError> {
    if bytes.len() < 2 {
        return Err(eof());
    }
    let utflen = (((bytes[0] as i32) & 0xFF) << 8 | ((bytes[1] as i32) & 0xFF)) as usize;
    let body = &bytes[2..];
    if body.len() < utflen {
        return Err(eof());
    }
    let mut chars: Vec<u16> = Vec::with_capacity(utflen);
    let mut i = 0usize;
    while i < utflen {
        let c = (body[i] as i32) & 0xFF;
        match c >> 4 {
            0..=7 => {
                // 0xxxxxxx
                i += 1;
                chars.push(c as u16);
            }
            12 | 13 => {
                // 110x xxxx  10xx xxxx
                i += 2;
                if i > utflen {
                    return Err(JavaError::Io("UTFDataFormatException".to_string()));
                }
                let c2 = (body[i - 1] as i32) & 0xFF;
                if (c2 & 0xC0) != 0x80 {
                    return Err(JavaError::Io("UTFDataFormatException".to_string()));
                }
                chars.push((((c & 0x1F) << 6) | (c2 & 0x3F)) as u16);
            }
            14 => {
                // 1110 xxxx  10xx xxxx  10xx xxxx
                i += 3;
                if i > utflen {
                    return Err(JavaError::Io("UTFDataFormatException".to_string()));
                }
                let c2 = (body[i - 2] as i32) & 0xFF;
                let c3 = (body[i - 1] as i32) & 0xFF;
                if (c2 & 0xC0) != 0x80 || (c3 & 0xC0) != 0x80 {
                    return Err(JavaError::Io("UTFDataFormatException".to_string()));
                }
                chars.push((((c & 0x0F) << 12) | ((c2 & 0x3F) << 6) | (c3 & 0x3F)) as u16);
            }
            _ => return Err(JavaError::Io("UTFDataFormatException".to_string())),
        }
    }
    // The chars are UTF-16 code units; assemble as Java `String` does.
    Ok(String::from_utf16_lossy(&chars))
}

/// `new String(byte[])` on a CLDC/MIDP device: the default charset is
/// ISO-8859-1, so each byte maps 1:1 to `U+0000..=U+00FF`. Used by the `.lng`
/// flag-0 (Latin-1) path.
pub fn string_latin1(bytes: &[i8]) -> String {
    bytes.iter().map(|&b| (b as u8) as char).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_and_int_roundtrip_big_endian() {
        let mut s = ByteSink::new();
        s.write_short(0x1234);
        s.write_int(-2);
        assert_eq!(s.buf, vec![0x12, 0x34, -1, -1, -1, -2]);
        let mut r = ByteSource::new(s.to_byte_array());
        assert_eq!(r.read_short().unwrap(), 0x1234);
        assert_eq!(r.read_int().unwrap(), -2);
        // Past the end raises EOF, never panics.
        assert!(r.read_short().is_err());
    }

    #[test]
    fn long_roundtrip_big_endian_including_negative() {
        let mut s = ByteSink::new();
        s.write_long(0x0102030405060708);
        s.write_long(-1); // 0xFFFFFFFFFFFFFFFF
        s.write_long(i64::MIN); // top bit set: proves the sign-extended top byte
        assert_eq!(s.buf[0..8], [1, 2, 3, 4, 5, 6, 7, 8]);
        let mut r = ByteSource::new(s.to_byte_array());
        assert_eq!(r.read_long().unwrap(), 0x0102030405060708);
        assert_eq!(r.read_long().unwrap(), -1);
        assert_eq!(r.read_long().unwrap(), i64::MIN);
        // A short buffer (7 of the needed 8 bytes) raises EOF, never panics.
        let mut short = ByteSource::new(vec![0, 0, 0, 0, 0, 0, 0]);
        assert!(short.read_long().is_err());
    }

    #[test]
    fn latin1_decodes_high_bytes() {
        // 0xA9 = ©, 0xE9 = é — not valid UTF-8 lead bytes alone, proving the
        // Latin-1 path is distinct.
        let bytes: Vec<i8> = vec![0xA9u8 as i8, b' ' as i8, 0xE9u8 as i8];
        assert_eq!(string_latin1(&bytes), "© é");
    }

    #[test]
    fn read_utf_decodes_modified_utf8_two_byte() {
        // "Дух" in UTF-8 = D0 94 D1 83 D1 85, length 6.
        let body = [0xD0u8, 0x94, 0xD1, 0x83, 0xD1, 0x85];
        let mut framed: Vec<i8> = vec![0, 6];
        framed.extend(body.iter().map(|&b| b as i8));
        assert_eq!(read_utf(&framed).unwrap(), "Дух");
    }
}
