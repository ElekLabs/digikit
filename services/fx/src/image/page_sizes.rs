//! Sizes, record offsets and table versions of the effect pages.

/// The magic of the bound table (word 0, set last).
pub(crate) const INFO_MAGIC: u32 = 0x4658_5047; // "FXPG"
pub(crate) const KNOBS: usize = 7;
pub(crate) const WORDS: usize = 8; // the knobs and MIX
pub(crate) const TEXT: usize = 24;
pub(crate) const REP_SIZE: usize = 48;
pub(crate) const KNOB_REC: usize = 52;
pub(crate) const KNOB_AT: usize = 48;
pub(crate) const RAW_MAX: i32 = 0x7f00;
pub(crate) const RAW_F: f32 = 32512.0; // 0x7f00

/// The words of the table that the device facts and the blocks make, and of the whole table with the computed words.
pub(crate) const IMAGE_WORDS: usize = 64;
pub(crate) const TAB_WORDS: usize = 72;
pub(crate) const ROW_BYTES: usize = 0x2c;
pub(crate) const IDS_MAX: usize = 8;
pub(crate) const DEFS_MAX: usize = 64;

/// The bits of a knob record's display word: the knob is bipolar; it has steps (`DK_PARAM_STEPPED`), so its value is not smoothed.
pub(crate) const KNOB_BIPOLAR: u32 = 1;
pub(crate) const KNOB_STEPPED: u32 = 2;
