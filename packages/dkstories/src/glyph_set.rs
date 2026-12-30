//! The glyph JSON of `glyphs.mjs json` as columns, and the C `dk_glyph` records of it that a story draws.
use serde_json::Value;
use std::collections::HashMap;

/// One glyph: `frames[f]` holds `w` columns, bit 31 the top row (the layout of <dk/design/glyph.h>).
pub struct Glyph {
    pub w: usize,
    pub h: usize,
    pub kind: u8,
    pub range: u8,
    pub frames: Vec<Vec<u32>>,
    pub value_map: Vec<u16>,
}

pub struct GlyphSet(HashMap<String, Glyph>);

fn unpack(w: usize, h: usize, hex: &str) -> Result<Vec<u32>, String> {
    if h == 0 || h > 32 || !hex.len().is_multiple_of(2) {
        return Err(format!("a {w}x{h} frame of {} hex digits", hex.len()));
    }
    let bytes: Vec<u8> = (0..hex.len() / 2)
        .map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).map_err(|e| e.to_string()))
        .collect::<Result<_, _>>()?;
    let mut columns = vec![0u32; w];
    for y in 0..h {
        for (x, column) in columns.iter_mut().enumerate() {
            let i = y * w + x;
            if bytes
                .get(i >> 3)
                .is_some_and(|b| b & (0x80 >> (i & 7)) != 0)
            {
                *column |= 1 << (31 - y);
            }
        }
    }
    Ok(columns)
}

impl GlyphSet {
    pub fn parse(json: &str) -> Result<Self, String> {
        let v: Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
        let mut map = HashMap::new();
        for g in v["glyphs"].as_array().ok_or("no glyphs")? {
            let id = g["id"].as_str().ok_or("glyph without id")?.to_string();
            let (w, h) = (
                g["w"].as_u64().unwrap_or(0) as usize,
                g["h"].as_u64().unwrap_or(0) as usize,
            );
            let frames = g["frames"]
                .as_array()
                .ok_or_else(|| format!("{id}: no frames"))?
                .iter()
                .map(|f| unpack(w, h, f.as_str().unwrap_or("")).map_err(|e| format!("{id}: {e}")))
                .collect::<Result<Vec<_>, _>>()?;
            let kind = match g["kind"].as_str() {
                Some("value") => 1,
                Some("states") => 2,
                _ => 0,
            };
            let range = match g["range"].as_str() {
                Some("unipolar") => 1,
                Some("bipolar") => 2,
                _ => 0,
            };
            let value_map = g["valueMap"]
                .as_array()
                .map(|a| a.iter().map(|n| n.as_u64().unwrap_or(0) as u16).collect())
                .unwrap_or_default();
            map.insert(
                id,
                Glyph {
                    w,
                    h,
                    kind,
                    range,
                    frames,
                    value_map,
                },
            );
        }
        Ok(GlyphSet(map))
    }
    pub fn iter(&self) -> impl Iterator<Item = (&String, &Glyph)> {
        self.0.iter()
    }
    pub fn get(&self, id: &str) -> Option<&Glyph> {
        self.0.get(id)
    }
}
