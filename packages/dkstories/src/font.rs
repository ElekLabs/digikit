//! The digikit fonts of the host reference canvas: the shapes of `fonts/small` and `fonts/large` (the glyph set) with the stock metrics (`fonts/metrics.mjs`).
use crate::glyph_set::GlyphSet;
use serde_json::Value;

pub struct Font {
    height: i32,
    /// the rows the firmware draws the glyphs below the box top
    bearing: i32,
    spacing: i32,
    first: u8,
    widths: Vec<u8>,
    /// the columns of each character, bit 31 the top row of the glyph box
    columns: Vec<Vec<u32>>,
}

impl Font {
    fn new(set: &GlyphSet, id: &str, first: u8, metrics: &Value) -> Result<Self, String> {
        let g = set
            .get(id)
            .ok_or_else(|| format!("{id} is not in the glyph set"))?;
        let widths: Vec<u8> = metrics["widths"]
            .as_array()
            .ok_or("no widths")?
            .iter()
            .map(|n| n.as_u64().unwrap_or(0) as u8)
            .collect();
        if widths.len() != g.frames.len() {
            return Err(format!(
                "{id}: {} shapes for {} widths",
                g.frames.len(),
                widths.len()
            ));
        }
        Ok(Font {
            height: metrics["height"].as_i64().ok_or("no height")? as i32,
            bearing: metrics["bearing"].as_i64().ok_or("no bearing")? as i32,
            spacing: metrics["spacing"].as_i64().ok_or("no spacing")? as i32,
            first,
            widths,
            columns: g.frames.clone(),
        })
    }
    /// The rows of the glyph box.
    pub fn height(&self) -> i32 {
        self.height
    }
    /// The rows the glyphs sit below the box top.
    pub fn bearing(&self) -> i32 {
        self.bearing
    }
    fn index(&self, ch: u8) -> Option<usize> {
        let i = ch.checked_sub(self.first)? as usize;
        (i < self.widths.len()).then_some(i)
    }
    /// The width of `text` as the firmware's width routine adds it: the glyph widths plus one spacing between neighbours. A character with no glyph has none.
    pub fn text_width(&self, text: &[u8]) -> i32 {
        let known: Vec<i32> = text
            .iter()
            .filter_map(|&c| self.index(c))
            .map(|i| self.widths[i] as i32)
            .collect();
        known.iter().sum::<i32>() + self.spacing * (known.len() as i32 - 1).max(0)
    }
    /// Each character of `text` with the x of its left edge, from `x`.
    pub fn place<'a>(
        &'a self,
        x: i32,
        text: &'a [u8],
    ) -> impl Iterator<Item = (i32, &'a [u32])> + 'a {
        let mut at = x;
        text.iter().filter_map(move |&c| {
            let i = self.index(c)?;
            let here = at;
            at += self.widths[i] as i32 + self.spacing;
            Some((here, &self.columns[i][..self.widths[i] as usize]))
        })
    }
}

pub struct Fonts {
    pub small: Font,
    pub large: Font,
}

impl Fonts {
    /// `metrics` is the output of `glyphs.mjs font json`.
    pub fn new(set: &GlyphSet, metrics: &str) -> Result<Self, String> {
        let m: Value = serde_json::from_str(metrics).map_err(|e| e.to_string())?;
        let first = m["first"].as_u64().ok_or("no first")? as u8;
        Ok(Fonts {
            small: Font::new(set, "fonts/small", first, &m["small"])?,
            large: Font::new(set, "fonts/large", first, &m["large"])?,
        })
    }
}
