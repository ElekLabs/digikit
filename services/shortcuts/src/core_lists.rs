//! The two lists of the core as the service reads them (docs/plans/extensible-architecture.md 4.4): every action of the loaded modules, and their key bindings, both in module load order.
use crate::paged::Paged;
use dkrt_abi::binding::{ActionRow, BindingRow, SourceKind};
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::provider::Status;

/// The actions of the loaded modules, from the `from`th on.
pub fn actions<C: CoreApi>(core: &C, from: u32) -> impl Iterator<Item = ActionRow> + '_ {
    Paged::new(
        from,
        ActionRow::EMPTY,
        |at, out: &mut [ActionRow]| -> Result<usize, Status> { core.actions(at, out) },
    )
}

/// The bindings of keys, from the `from`th on.
pub fn key_bindings<C: CoreApi>(core: &C, from: u32) -> impl Iterator<Item = BindingRow> + '_ {
    Paged::new(
        from,
        BindingRow::EMPTY,
        |at, out: &mut [BindingRow]| -> Result<usize, Status> {
            core.bindings(SourceKind::KEY.0, at, out)
        },
    )
}

/// The hold key and the press key or key group of a key binding's source (`dk_binding_def`: two big-endian halves).
pub fn key_source(source: [u8; 4]) -> (u16, u16) {
    (
        u16::from_be_bytes([source[0], source[1]]),
        u16::from_be_bytes([source[2], source[3]]),
    )
}
