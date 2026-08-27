//! Content-addressed identity of the OFFICIAL builds.
//!
//! `builds.toml` is the tracked provenance authority; identity is the payload
//! `sha256`, never the filename (rulebook R2/R10). The import layer identifies
//! which official build it was handed by hashing the JAR bytes and looking the
//! digest up in the closed table below, so it can record the build's id and its
//! *reconciled* content language (`builds.toml`'s `language`, which corrects the
//! lying `ldf` codes and filenames). An unknown digest yields `None`: we only
//! claim a content language for builds whose provenance we have reviewed.
//!
//! The five rows mirror the `[[payload]] official = true` entries of
//! `java/reconstruction/builds.toml` exactly; the fan `[[archived]]` mods are
//! deliberately not listed (they are not recovery targets).

use sha2::{Digest, Sha256};

use crate::ids::ContentLanguage;

/// One official build's reviewed identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KnownBuild {
    /// The `builds.toml` id, e.g. `"handygames_en_v10"`.
    pub id: &'static str,
    /// The reconciled text language of the string pool.
    pub language: ContentLanguage,
}

/// (sha256 hex, id, reconciled content language) for every official payload.
const OFFICIAL: &[(&str, &str, ContentLanguage)] = &[
    (
        "284d5a5c13f0707527b33a62f9cb9147c0ec7ab6df2c74431efd899a7b7d33ff",
        "handygames_en_v10",
        ContentLanguage::English,
    ),
    (
        "d69f5a6dfb23bd1e81354f975a45e4cf16ca46b0262bb799c807920f60c30dae",
        "gothic3_ru_v10",
        ContentLanguage::Russian,
    ),
    (
        "3f92345a6357339fdb1f6e6438747ae190d82e6654ba3eca792b5015384853dc",
        "gothic3_zip_v10",
        ContentLanguage::Chinese,
    ),
    (
        "4d597c5340618a77bbb9602a3212637ef3a4917fcb044a3e75d2a483f4212673",
        "gothic3_zip_v10a",
        ContentLanguage::Chinese,
    ),
    (
        "513bf05c9a7939eb1ee0e0990dcfaa9484c7a54e815497e253b6df8acdb5b78d",
        "pl_en_v10",
        ContentLanguage::Polish,
    ),
];

/// The lowercase hex SHA-256 of a byte slice.
pub fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(digest.len() * 2);
    for b in digest {
        // Two lowercase hex nibbles per byte; `write!` to a String never fails.
        out.push(char::from_digit((b >> 4) as u32, 16).unwrap());
        out.push(char::from_digit((b & 0x0F) as u32, 16).unwrap());
    }
    out
}

/// Identify an official build by hashing its JAR bytes, or `None` if the digest
/// is not one of the five reviewed official payloads.
pub fn identify(jar: &[u8]) -> Option<KnownBuild> {
    let hex = sha256_hex(jar);
    OFFICIAL
        .iter()
        .find(|(sha, _, _)| *sha == hex)
        .map(|(_, id, language)| KnownBuild {
            id,
            language: *language,
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_the_empty_input_to_the_known_sha256() {
        // The SHA-256 of the empty string is a fixed, well-known vector; this
        // pins the hex encoder without any game bytes (rulebook R1).
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }

    #[test]
    fn unknown_bytes_are_not_an_official_build() {
        assert_eq!(identify(b"not a real jar"), None);
    }
}
