//! The builder calls of the effects (docs/plans/sdk.md 6.2) and their commit (6.3), as the fx service has them: the calls that name an effect, its page and its knobs
//! (`dk_fx_add`, `dk_fx_add_page`, `dk_fx_page_add_param`, `dk_fx_set_routes`, `dk_fx_set_mix`) are the service's exports (`dks/src/builder.rs`), and the state they fill is the
//! owner's [`Builder`]: one module is in `init` at a time.
//!
//! `Records::begin` opens the collection for module record `rec`, every call appends to it, and `Records::commit` checks it and lowers it to the effect records of the `register`
//! section in two passes over the loader's `RecordSink` (`PREPARE` checks and measures, `WRITE` writes and declares the route flags and defaults of the effects' DSP rows). The
//! loader gives the block to the registry walker, which calls this service's `check` and `apply`.
//!
//! Declared effects (docs/design/parameter-table.md) come as plain entries (`EffectEntry`) and join the same collection (`Build::declare`), so everything after it is one path.
//! Nothing calls it yet: the service is to be given the entries through `CoreApi`, and reads no module memory itself.
//!
//! A call never fails one by one: on overflow, on a bad argument, outside `init` or with a handle that is not ours it returns the placeholder handle (`placeholder`), the
//! first error is kept, and the setters ignore a placeholder. The error is reported at the commit.
mod builder;
mod collection;
mod commit;
mod effect_entry;
mod effect_record;
mod effect_rule;
mod entry_lowering;
mod lowering;
mod row_wants;
pub use builder::*;
pub use collection::*;
pub use effect_entry::*;
pub use effect_record::*;
pub use effect_rule::*;
pub use lowering::*;
pub use row_wants::*;
