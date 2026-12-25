//! The voice rows the machines service keeps: for each free voice row of the DSP's registry (`core/dyndsp`) the machine type claimed for it, its owner, whether its
//! type word was written to the DSP, and what the service publishes for it; for each module record the rows it owns. The table of `Voices`; the DSP loader's own state
//! (`DspState`) holds none of it. The rows start free (`FREE_TYPE`).
use core::ptr::addr_of_mut;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::dsp::{FREE_TYPE, MAX_ROWS, PLACEHOLDER_OWNER};
use dkrt_abi::REC_MAX;
use dkrt_svc_rows::RowTable;

/// The words of the table. Per voice row: the type claimed for it (`FREE_TYPE` when free), the pc to publish, the declared ranges of knobs 0 to 7 (min | max << 16,
/// 0: undeclared), its owner (module record + 1, `PLACEHOLDER_OWNER` for a MISSING placeholder, 0: free), whether its type word was written to the DSP (so it needs
/// clearing; 2: it reuses a placeholder that the DSP holds), the note_on pc (0: none), the byte address of voice 0's state, the bytes between states, the bytes cleared at
/// note-on, and the latch mask. Per module record: the voice rows it owns (bit mask).
///
/// The service changes them through the verbs of `VoiceRows` only; a host test reads and seeds a copy (`VoiceRows::image`, `VoiceRows::load`).
#[derive(Clone, Copy)]
#[repr(C)]
pub struct RowsImage {
    pub mod_rows: [u32; REC_MAX],
    pub row_type: [u32; MAX_ROWS],
    pub row_pc: [u32; MAX_ROWS],
    pub row_rng: [[u32; 8]; MAX_ROWS],
    pub row_owner: [u8; MAX_ROWS],
    pub row_pub: [u8; MAX_ROWS],
    pub row_note_on: [u32; MAX_ROWS],
    pub row_state_base: [u32; MAX_ROWS],
    pub row_stride: [u32; MAX_ROWS],
    pub row_clear: [u32; MAX_ROWS],
    pub row_latched: [u32; MAX_ROWS],
}

/// What a claim puts in a row.
pub(super) struct RowWords {
    pub(super) ty: u32,
    pub(super) pc: u32,
    pub(super) rng: [u32; 8],
    pub(super) note_on: u32,
    pub(super) state_base: u32,
    pub(super) stride: u32,
    pub(super) clear: u32,
    pub(super) latched: u32,
}

/// The voice rows.
pub struct VoiceRows {
    table: RowsImage,
}

impl VoiceRows {
    /// Every row free.
    pub(super) const fn new() -> VoiceRows {
        VoiceRows {
            table: RowsImage {
                mod_rows: [0; REC_MAX],
                row_type: [FREE_TYPE; MAX_ROWS],
                row_pc: [0; MAX_ROWS],
                row_rng: [[0; 8]; MAX_ROWS],
                row_owner: [0; MAX_ROWS],
                row_pub: [0; MAX_ROWS],
                row_note_on: [0; MAX_ROWS],
                row_state_base: [0; MAX_ROWS],
                row_stride: [0; MAX_ROWS],
                row_clear: [0; MAX_ROWS],
                row_latched: [0; MAX_ROWS],
            },
        }
    }

    /// `new` in place, over zero bytes: the free type is the one word that is not zero.
    ///
    /// # Safety
    /// `at` points to zero bytes of a `VoiceRows`.
    pub(super) unsafe fn init_in(at: *mut VoiceRows) {
        addr_of_mut!((*at).table.row_type).write([FREE_TYPE; MAX_ROWS]);
    }

    /// The owner of each row.
    pub(super) fn owners(&self) -> &[u8; MAX_ROWS] {
        &self.table.row_owner
    }

    pub(super) fn owner(&self, k: usize) -> u8 {
        self.table.row_owner[k]
    }

    pub(super) fn type_of(&self, k: usize) -> u32 {
        self.table.row_type[k]
    }

    pub(super) fn is_placeholder(&self, k: usize) -> bool {
        self.table.row_owner[k] == PLACEHOLDER_OWNER
    }

    /// The note_on pc of row `k` (0: none).
    pub(super) fn note_on(&self, k: usize) -> u32 {
        self.table.row_note_on[k]
    }

    /// Whether row `k` holds a row the DSP was told of.
    pub(super) fn published(&self, k: usize) -> u8 {
        self.table.row_pub[k]
    }

    /// The mark the DSP loader sets when the word that makes row `k` live went out.
    pub(super) fn publish_mark(&mut self, k: usize) -> &mut u8 {
        &mut self.table.row_pub[k]
    }

    /// Row `k` is no row of the DSP any more, and stays its module's.
    pub(super) fn unpublish(&mut self, k: usize) {
        self.table.row_pub[k] = 0;
    }

    pub(super) fn mod_rows(&self, rec: usize) -> u32 {
        self.table.mod_rows[rec]
    }

    pub(super) fn set_mod_rows(&mut self, rec: usize, rows: u32) {
        self.table.mod_rows[rec] = rows;
    }

    pub(super) fn forget_mod_row(&mut self, rec: usize, k: usize) {
        self.table.mod_rows[rec] &= !(1 << k);
    }

    /// Row `k` to `owner`, `ty` and `pc` with every other field cleared (a free row, or a placeholder).
    #[inline(never)]
    pub(super) fn reset(&mut self, k: usize, owner: u8, ty: u32, pc: u32) {
        let d = &mut self.table;
        d.row_owner[k] = owner;
        d.row_type[k] = ty;
        d.row_pub[k] = 0;
        d.row_pc[k] = pc;
        d.row_rng[k] = [0; 8];
        d.row_note_on[k] = 0;
        d.row_state_base[k] = 0;
        d.row_stride[k] = 0;
        d.row_clear[k] = 0;
        d.row_latched[k] = 0;
    }

    /// Row `k` to module record `rec` with the words `w`; `published` is 2 when the DSP holds a disabled placeholder of the type.
    pub(super) fn claim(&mut self, k: usize, rec: usize, w: RowWords, published: u8) {
        let d = &mut self.table;
        d.row_type[k] = w.ty;
        d.row_pc[k] = w.pc;
        d.row_rng[k] = w.rng;
        d.row_note_on[k] = w.note_on;
        d.row_state_base[k] = w.state_base;
        d.row_stride[k] = w.stride;
        d.row_clear[k] = w.clear;
        d.row_latched[k] = w.latched;
        d.row_owner[k] = rec as u8 + 1;
        d.row_pub[k] = published;
    }

    /// The knob ranges and the latch mask of row `k`.
    pub(super) fn declare(&mut self, k: usize, rng: [u32; 8], latched: u32) {
        self.table.row_rng[k] = rng;
        self.table.row_latched[k] = latched;
    }

    /// The word of row `k` at step `step` of its publication: (offset in the DSP's row, value). The order is the steps': the 8 ranges, the pc, note_on, state base,
    /// stride, clear bytes, the latch mask, the zeroed-tracks mask, the disabled word cleared, the type.
    pub(super) fn step_word(&self, k: usize, step: u32) -> (u32, u32) {
        let d = &self.table;
        if step < 8 {
            (2 + step, d.row_rng[k][step as usize])
        } else if step == 8 {
            (1, d.row_pc[k])
        } else if step == 9 {
            (16, d.row_note_on[k])
        } else if step == 10 {
            (17, d.row_state_base[k])
        } else if step == 11 {
            (18, d.row_stride[k])
        } else if step == 12 {
            (19, d.row_clear[k])
        } else if step == 13 {
            (22, d.row_latched[k])
        } else if step == 14 {
            (23, 0) // no track has had its state zeroed since this load (the adapter zeroes it at the track's first note-on)
        } else if step == 15 {
            (10, 0)
        } else {
            (0, d.row_type[k])
        }
    }

    /// Publish the machines of every module record for the MODULES reply (`published`): call it when a change of the machine rows or of these rows is complete.
    pub(super) fn publish<C: CoreApi>(&self, core: &C, types: &RowTable) {
        let d = &self.table;
        crate::published::publish(core, types, &d.row_owner, &d.row_type, &d.mod_rows);
    }
}

#[cfg(any(test, feature = "test-support"))]
impl VoiceRows {
    /// A copy of the table: a host test reads the rows through it.
    pub fn image(&self) -> RowsImage {
        self.table
    }

    /// Seed the rows: a host test of the runtime's cleanup sets states that no run of the service gives on demand.
    pub fn load(&mut self, image: RowsImage) {
        self.table = image;
    }
}
