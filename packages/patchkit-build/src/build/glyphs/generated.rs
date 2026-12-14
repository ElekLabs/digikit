//! What the build makes from glyph JSON: the two C files and the digest that keys the module build on them. The native build writes them to
//! the temporary include folder (`workbench::Header`); the browser gets them from `patchkit.wasm` (`wasm::glyph_files`).

use super::c_files::render;
use super::json::GlyphSet;
use crate::error::*;
use sha2::{Digest, Sha256};

/// The generated header, which a module includes as `<dk_glyphs.h>`.
pub const HEADER: &str = "dk_glyphs.h";
/// The generated source, which is compiled with the module's first ColdFire C object.
pub const SOURCE: &str = "dk_glyphs.c";

pub struct Generated {
    /// Name and text of each file: the header, then the source.
    pub files: Vec<(String, String)>,
    /// Hashes the generated text: the part of the build key the glyphs add.
    pub digest: [u8; 32],
}

/// The C files of the glyph JSON `json` (the output of `glyphs.mjs json`).
pub fn generate(json: &str) -> Result<Generated> {
    let files = render(&GlyphSet::parse(json)?, HEADER)?;
    let mut digest = Sha256::new();
    for (name, text) in [(HEADER, &files.header), (SOURCE, &files.source)] {
        digest.update(name.as_bytes());
        digest.update(b"\0");
        digest.update(text.as_bytes());
        digest.update(b"\0");
    }
    Ok(Generated {
        files: vec![
            (HEADER.to_string(), files.header),
            (SOURCE.to_string(), files.source),
        ],
        digest: digest.finalize().into(),
    })
}
