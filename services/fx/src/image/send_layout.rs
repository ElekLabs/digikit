//! Routes, limits and the word names of the info table of the send cells.

/// The routes of an effect (`dkrt_sdk::DkrtFx`), and the bits of the flags word of its record (docs/design/digikit-dkm.md).
pub(crate) use dkheader::{FXF_DEFAULT_SEND, FXF_NOMASTER, FXF_SEND};

/// Cells of the send page the image can have at most (`[limits.max] send_slots`).
pub const SEND_MAX: usize = dkrt_sdk::proto::MAX_SEND_SLOTS as usize;
/// The bytes of the send amounts of one effect: the saved value and the DSP row's four words hold sixteen. The tracks of a device come from its profile (`DeviceFacts::tracks`).
pub(crate) const AMOUNTS: usize = 16;
/// UI-loop passes the loader counter must be still before the amounts are written back.
pub(crate) const SETTLE: u32 = 4;
/// UI-loop passes a 0 must stay in a Sound array before it counts as a turn to 0: the sound loader zeroes the array at the start of a load and the loader counter moves at its
/// end (a pass in between sees the zero; the restore after the count overwrites it before it is taken).
pub(crate) const ZERO_PASSES: u8 = 3;
/// Offset of the parameter array in a Sound object.
pub(crate) const SOUND_ARRAY: u32 = 0x14;
pub(crate) const KEY_MAX: usize = 48;

/// Words of the bound table of the effect pages (`image::w`; byte offset / 4).
pub(crate) mod w {
    pub const TPL_PERCENT: usize = 16;
    pub const CELLS: usize = 39;
    pub const ROW: usize = 40;
    pub const COUNT: usize = 41;
    pub const P_SEND: usize = 42;
    pub const IDX0: usize = 43;
    pub const TEMPLATE: usize = 45;
    pub const SOUND_OFF: usize = 46;
    pub const SOUND_STRIDE: usize = 47;
    pub const NSOUND: usize = 48;
}
