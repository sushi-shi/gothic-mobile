//! Read raw members out of an official build's JAR, in-process.
//!
//! The transliteration's resource map (`g.shell.resources`) is keyed by the MIDP
//! resource path (`"/a"`, `"/i"`, `"/c"`, `"/EN.MAIN.lng"`) and holds the raw pack
//! bytes as Java `byte` (`i8`). The game's `getResourceAsStream(name)` reads a JAR
//! entry whose name is `name` without the leading slash, so this reader maps
//! `"/a"` → the `a` entry. Deflate is the only codec the JARs use (the same codec
//! the content importer enables), so no display, subprocess, or extra codec is
//! needed — just the `zip` crate over the file bytes.

use std::io::Read;
use std::path::Path;

/// Everything that can go wrong materializing a member (loud, never a panic).
#[derive(Debug)]
pub enum JarError {
    /// The JAR file could not be read from disk.
    Io(std::io::Error),
    /// The bytes are not a readable ZIP/JAR archive.
    Archive(zip::result::ZipError),
    /// The archive opened but has no member with this name.
    MissingMember(String),
}

impl std::fmt::Display for JarError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            JarError::Io(e) => write!(f, "reading the JAR file: {e}"),
            JarError::Archive(e) => write!(f, "opening the JAR as a ZIP archive: {e}"),
            JarError::MissingMember(m) => write!(f, "the JAR has no member `{m}`"),
        }
    }
}

impl std::error::Error for JarError {}

/// The whole JAR held in memory so many members can be pulled without re-reading
/// the file. Small (the baseline build is well under 1 MB).
pub struct Jar {
    archive: zip::ZipArchive<std::io::Cursor<Vec<u8>>>,
}

impl Jar {
    /// Open `path` as a JAR. Fails loudly (R1/R2) — a missing or corrupt archive
    /// is an error, never a silent empty result.
    pub fn open(path: &Path) -> Result<Jar, JarError> {
        let bytes = std::fs::read(path).map_err(JarError::Io)?;
        let archive =
            zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(JarError::Archive)?;
        Ok(Jar { archive })
    }

    /// The bytes of member `name` (a JAR entry name, e.g. `"a"` or `"EN.MAIN.lng"`),
    /// as the Java `byte[]` (`i8`) the transliteration's resource map stores.
    pub fn member_i8(&mut self, name: &str) -> Result<Vec<i8>, JarError> {
        let mut entry = self
            .archive
            .by_name(name)
            .map_err(|_| JarError::MissingMember(name.to_string()))?;
        let mut bytes = Vec::with_capacity(entry.size() as usize);
        entry.read_to_end(&mut bytes).map_err(JarError::Io)?;
        Ok(bytes.into_iter().map(|b| b as i8).collect())
    }
}
