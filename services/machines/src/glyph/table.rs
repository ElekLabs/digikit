//! The glyph of each parameter code: set by the builder's `apply` (machine parameters) or by the fx service (its parameter codes), looked up by the hook of the cell paint.

/// Entries of the table: every machine parameter row and the effects' knob rows of the devices, with room to spare.
pub const GLYPHS: usize = 96;

/// The glyph of one parameter code: the module's `dk_glyph` (an address in its image) and the range of the parameter, raw (unit times 256), which the frame a value picks is taken
/// over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    pub code: u32,
    pub glyph: u32,
    pub min: i32,
    pub max: i32,
}

const VACANT: Entry = Entry {
    code: 0,
    glyph: 0,
    min: 0,
    max: 0,
};

/// The table the owner holds. All-zero bytes are an empty table (a vacant entry has no glyph).
pub struct GlyphTable {
    entries: [Entry; GLYPHS],
}

impl GlyphTable {
    pub const fn new() -> GlyphTable {
        GlyphTable {
            entries: [VACANT; GLYPHS],
        }
    }

    /// Give parameter `code` the glyph at `glyph` (0 clears it): an entry for the code is replaced, else the first vacant one is taken. `false` when the table is full.
    pub fn set(&mut self, code: u32, glyph: u32, min: i32, max: i32) -> bool {
        if code == 0 {
            return false;
        }
        let mut free = None;
        let mut at = None;
        for (i, e) in self.entries.iter().enumerate() {
            if e.glyph != 0 && e.code == code {
                at = Some(i);
            } else if e.glyph == 0 && free.is_none() {
                free = Some(i);
            }
        }
        if glyph == 0 {
            if let Some(i) = at {
                self.entries[i] = VACANT;
            }
            return true;
        }
        match at.or(free) {
            Some(i) => {
                self.entries[i] = Entry {
                    code,
                    glyph,
                    min,
                    max,
                };
                true
            }
            None => false,
        }
    }

    /// The entry of parameter `code`, if it has a glyph.
    pub fn find(&self, code: u32) -> Option<Entry> {
        if code == 0 {
            return None;
        }
        self.entries
            .iter()
            .find(|e| e.glyph != 0 && e.code == code)
            .copied()
    }

    /// Whether any parameter has a glyph: a table with none lets the hook pass at one test.
    pub fn is_empty(&self) -> bool {
        self.entries.iter().all(|e| e.glyph == 0)
    }
}

impl Default for GlyphTable {
    fn default() -> GlyphTable {
        GlyphTable::new()
    }
}

#[cfg(test)]
mod tests;
