//! `HG` resource access — `getResourceAsStream` and `open_resource_stream`.
//!
//! Implementation #1: strict transliteration. Source: class `HG` (GameShell),
//! method `HG.a:(Ljava/lang/String;)Ljava/io/DataInputStream;` (cfr line 139).
//!
//! `getResourceAsStream` is the classloader surface; here it reads the `resources`
//! map on the shell (path → bytes), standing in for
//! `HG.instance.getClass().getResourceAsStream(path)` (a recorded modeling choice
//! — the classpath is data on the `Game`, not a JVM classloader).

use crate::game::Game;
use crate::jio::ByteSource;
use gothic_jvm::JavaError;

/// `HG.instance.getClass().getResourceAsStream(path)` — a fresh read cursor over
/// the resource bytes, or `None` if the resource is absent.
pub fn get_resource_stream(g: &Game, path: &str) -> Option<ByteSource> {
    g.shell
        .resources
        .get(path)
        .map(|bytes| ByteSource::new(bytes.clone()))
}

/// `HG.a:(Ljava/lang/String;)Ljava/io/DataInputStream;` — `open_resource_stream`.
/// Wraps the resource stream in a `DataInputStream`; a **missing** resource
/// throws `NullPointerException` (the original's explicit `throw`, faithfully
/// reproduced as a returned `JavaError` for the caller's guard).
pub fn open_resource_stream(g: &Game, path: &str) -> Result<ByteSource, JavaError> {
    // try { is = getResourceAsStream(path); if (is != null) dis = new DataInputStream(is); }
    // catch (Exception) {}  — the map lookup cannot throw, so the catch is inert.
    let dis = get_resource_stream(g, path);
    match dis {
        Some(s) => Ok(s),
        None => Err(JavaError::NullPointer),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn present_resource_opens_missing_resource_throws_npe() {
        let mut g = Game::default();
        g.shell
            .resources
            .insert("/c".to_string(), vec![0, 0, 0, 1, 0, 0, 0, 42]);
        assert!(open_resource_stream(&g, "/c").is_ok());
        assert!(matches!(
            open_resource_stream(&g, "/missing"),
            Err(JavaError::NullPointer)
        ));
    }
}
