//! Whether a declared parameter is a choice (a list or a picker) and not a number: the one place of this crate that says it. PR #1668 brings the rule to
//! `dkrt_sdk::choice`, which also knows offered options; this file then only calls it.

/// `DK_ROW_ONOFF`, `DK_ROW_PLAY` and `DK_ROW_SLOT` of sdk/decl/page.toml.
const CHOICE_ROWS: [u16; 3] = [3, 5, 6];
/// `DK_GLYPH_KIND_STATES`: a glyph with one picture for each state.
const GLYPH_KIND_STATES: u8 = 2;

/// `row` is the row template of the knob (`DK_ROW_*`), `glyph` the kind of its glyph, 0 for none.
pub(crate) fn is_choice(row: u16, glyph: u8) -> bool {
    CHOICE_ROWS.contains(&row) || glyph == GLYPH_KIND_STATES
}

#[cfg(test)]
mod tests;
