//! Which parameters of a module's records are one machine's.
use crate::native_words::NativeSlot;
use crate::registry::KNOB_PARAM;
use dkrt_abi::mem::rd32;
use dkrt_abi::provider::Consumer;
use dkrt_sdk::records::{KIND_MACHINE, KIND_PAGE, SERVICE_MACHINE, SERVICE_PAGE};

/// Is parameter `index` of the file one of the machine with the record id `machine`, at place `unit` of the module's machine table: on a knob that its machine record
/// or one of its page records names, or on a word of its sound (`words`)?
///
/// # Safety
/// `consumer` holds a checked section.
pub(crate) unsafe fn has_param(
    consumer: &Consumer<'_>,
    machine: u32,
    unit: Option<usize>,
    words: &[Option<NativeSlot>],
    index: usize,
) -> bool {
    for (service, kind, offset) in [
        (SERVICE_MACHINE, KIND_MACHINE, 20),
        (SERVICE_PAGE, KIND_PAGE, 4),
    ] {
        for body in consumer.records(service, kind) {
            let row = body.as_ptr();
            if rd32(row) == machine
                && (0..8).any(|j| rd32(row.add(offset + 4 * j)) == (KNOB_PARAM | index as u32))
            {
                return true;
            }
        }
    }
    matches!(words.get(index), Some(Some(s)) if unit == Some(usize::from(s.unit)))
}
