//! Reading a font's family and style, and the content hash in its link name.
//!
//! The fallback-folder entry is named `<family>-<style>-<hash8>.<ext>` (PLAN
//! section 5.12). `ttf-parser` reads the `name` table; `blake3` hashes the
//! whole file, so two fonts that share a family name still get distinct
//! entries and identical files from different releases can be deduplicated.
//!
//! A TrueType collection (`.ttc`) is linked whole and named after its first
//! face.

use ttf_parser::{Face, name_id};

use crate::naming;

/// A parsed font file: the names its link carries and its content hash.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FontFace {
    /// The family name from the `name` table (`Unknown` when it has none).
    pub family: String,
    /// The style name (`Regular` when the font has none).
    pub style: String,
    /// The full BLAKE3 hash, as lowercase hex.
    pub hash: String,
}

impl FontFace {
    /// Read the first face of a font file and hash the whole file.
    ///
    /// # Errors
    ///
    /// The bytes are not a TrueType, OpenType or collection face.
    pub fn parse(bytes: &[u8]) -> Result<Self, ttf_parser::FaceParsingError> {
        // Index 0 is the first face, and the only face of a plain font file.
        let face = Face::parse(bytes, 0)?;
        Ok(Self {
            family: table_name(&face, [name_id::TYPOGRAPHIC_FAMILY, name_id::FAMILY])
                .unwrap_or_else(|| "Unknown".to_owned()),
            style: table_name(&face, [name_id::TYPOGRAPHIC_SUBFAMILY, name_id::SUBFAMILY])
                .unwrap_or_else(|| "Regular".to_owned()),
            hash: blake3::hash(bytes).to_hex().to_string(),
        })
    }

    /// The first eight hex digits of the content hash.
    #[must_use]
    pub fn hash8(&self) -> &str {
        self.hash.get(..8).unwrap_or(&self.hash)
    }

    /// The link name inside the fallback folder, `<family>-<style>-<hash8>.<ext>`.
    #[must_use]
    pub fn link_name(&self, extension: &str) -> String {
        format!(
            "{}-{}-{}.{}",
            naming::sanitize(&self.family),
            naming::sanitize(&self.style),
            self.hash8(),
            extension.to_ascii_lowercase()
        )
    }
}

/// The first of `ids` the name table has, preferring the US English record.
fn table_name(face: &Face<'_>, ids: [u16; 2]) -> Option<String> {
    for id in ids {
        let mut fallback: Option<String> = None;
        for name in face.names().into_iter().filter(|name| name.name_id == id) {
            let Some(text) = name.to_string() else {
                continue;
            };
            let text = text.trim();
            if text.is_empty() {
                continue;
            }
            if name.language_id == 0x0409 {
                return Some(text.to_owned());
            }
            fallback.get_or_insert_with(|| text.to_owned());
        }
        if fallback.is_some() {
            return fallback;
        }
    }
    None
}
