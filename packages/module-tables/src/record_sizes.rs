//! [`RecordSizes`]: the sizes that SDKs have given out for one record of the declaration tables. A record starts with its own `size` and is read by it: a field past
//! it reads as 0, which means what a module of that time meant ([`crate::Entry`]). A size that was never given out is refused, by the loader and by the packer.

use crate::TableKind;
use dkrt_sdk::declaration as layout;

/// The sizes of one record, oldest first. A field added to a record adds the new size here, with the meaning of 0 in it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct RecordSizes(&'static [u32]);

const MACHINE: RecordSizes = RecordSizes(&[16]);
const EFFECT: RecordSizes = RecordSizes(&[32]);
/// An entry of the first size has no `offered` and `retired`; without them a list offers every option.
const PARAMETER: RecordSizes =
    RecordSizes(&[layout::PARAMETER_DEF_V1_BYTES, layout::PARAMETER_DEF_BYTES]);
const PAGE: RecordSizes = RecordSizes(&[64]);

// The build fails when a record of `sdk/decl` changes its size and its sizes here do not say so.
const _: () = {
    assert!(MACHINE.spans(layout::MACHINE_DEF_V1_BYTES, layout::MACHINE_DEF_BYTES));
    assert!(EFFECT.spans(layout::EFFECT_DEF_V1_BYTES, layout::EFFECT_DEF_BYTES));
    assert!(PARAMETER.spans(layout::PARAMETER_DEF_V1_BYTES, layout::PARAMETER_DEF_BYTES));
    assert!(PAGE.spans(layout::PAGE_DEF_V1_BYTES, layout::PAGE_DEF_BYTES));
};

impl RecordSizes {
    /// The sizes of the records of one table.
    pub const fn of(table: TableKind) -> RecordSizes {
        match table {
            TableKind::Machines => MACHINE,
            TableKind::Effects => EFFECT,
            TableKind::Parameters => PARAMETER,
            TableKind::Pages => PAGE,
        }
    }

    /// Was `size` given out?
    pub fn has(&self, size: u32) -> bool {
        self.0.contains(&size)
    }

    pub fn all(&self) -> &'static [u32] {
        self.0
    }

    /// Do the sizes run from the first version's to today's?
    const fn spans(&self, first: u32, today: u32) -> bool {
        self.0[0] == first && self.0[self.0.len() - 1] == today
    }
}
