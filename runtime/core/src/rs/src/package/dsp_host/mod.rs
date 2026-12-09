//! The DSP side of run-time modules (docs/design/digikit-dkm.md "DSP section", docs/findings/32-runtime-dsp-machines.md).
//!
//! A `.dkm` may carry SHARC+ code and data for the DSP. The runtime places it in a range of the DSP area (the `_dl_area` of
//! `core/dsp-link`, first fit, freed when the DSP part of a boot-time load fails), applies the relocations on the ColdFire, sends the bytes through the core's link queue (`link.rs`) and
//! publishes the module's voice rows. The transfer takes many audio blocks, so a load is a state machine that the UI-loop hook
//! advances (`step`); `dkrt_load` returns `LOADING` and the machine is listed only when the DSP code is acknowledged
//! and the voice rows are in.
//!
//! Voice rows (the voices registry of `core/dsp-voice`, scanned by the DSP for every voice it renders) are 24 words
//! (`ROW_WORDS`) and written as one sequence of word transfers through window 1 of `core/dsp-link`: the eight knob ranges (words 2 to 9: the
//! runtime guard clamps the machine's parameter words to them), the pc, the note_on pc (16), the state base (17), the state stride
//! (18) and the clear bytes (19), the latch mask (22), the zeroed-tracks mask (23) cleared, the guard's disabled-type word cleared, and the type
//! last (the row is still free until then: its type is `0xffffffff`, which no machine type equals), so the render scan never sees a
//! half-written row. A row is freed the other way round (type to `0xffffffff` first). The generation (20) and log level (21) words
//! are not written yet (0).
//!
//! Effect rows (DSP section version 4, `core/dynfx`): the rows of the effect chain of `core/fx` (24 words each, window 2 of `core/dsp-link`). An effect
//! record claims a free row (pc `0xffffffff`) when the range is reserved and publishes it after the code is acknowledged, as one sequence of word transfers: the
//! eight parameter words (the record's defaults), desc, state, `enabled` (1) and the pc last, so the chain never sees a half-written row. A row is freed
//! the other way round (the pc to `0xffffffff` first, then the adapter's `was`, `dis` and fault counters cleared). The effect's state is reserved in the
//! module's range behind the image, bss and voice states (`state_bytes` of its `dk_fx_desc`).
//!
//! Nothing here runs unless the file has a DSP section; the link to `core/dsp-link`, `core/dyndsp` and `core/dynfx` is optional.

mod advance;
mod area;
mod host;
mod sharc;

pub use advance::Advance;
pub use area::*;
pub(crate) use dkrt_abi::dsp::*;
pub(crate) use host::DspHost;
pub(crate) use sharc::*;
