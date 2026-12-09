//! The glyph JSON of `glyphs.mjs json` (packages/dkglyph/src/export.ts `GlyphJson`), the fields the C data needs.

use crate::error::*;
use serde::Deserialize;

#[derive(Deserialize)]
pub(super) struct GlyphSet {
    pub glyphs: Vec<Glyph>,
    /// Glyph files that failed to build, each `{id, message, where}`; empty for a set that built.
    #[serde(default)]
    errors: Vec<LoadError>,
}

#[derive(Deserialize)]
struct LoadError {
    id: String,
    message: String,
    r#where: String,
}

#[derive(Deserialize)]
pub(super) struct Glyph {
    pub id: String,
    pub kind: Kind,
    pub w: usize,
    pub h: usize,
    /// One hex string per frame: row-major, MSB first, padded to a whole byte.
    pub frames: Vec<String>,
    pub range: Option<Range>,
    #[serde(rename = "valueMap")]
    pub value_map: Option<Vec<usize>>,
    pub states: Option<Vec<String>>,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(super) enum Kind {
    Static,
    Value,
    States,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(super) enum Range {
    Unipolar,
    Bipolar,
}

impl GlyphSet {
    pub(super) fn parse(json: &str) -> Result<GlyphSet> {
        let set: GlyphSet = serde_json::from_str(json).map_err(|e| err!("glyph JSON: {e}"))?;
        if let Some(e) = set.errors.first() {
            return Err(err!(
                "glyph {}: {} ({}){}",
                e.id,
                e.message,
                e.r#where,
                if set.errors.len() > 1 {
                    format!(" and {} more", set.errors.len() - 1)
                } else {
                    String::new()
                }
            ));
        }
        Ok(set)
    }
}
