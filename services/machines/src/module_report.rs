//! The MODULES reply of one module record (`module_info`, `describe`), read from the published view (`published`).
use crate::published::VIEW;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::provider::WordSink;
use dkrt_abi::service::ModuleMachines;
use dkrt_abi::REC_MAX;

// `describe` gives five words: the core refuses a section with more than `DESCRIBE_WORDS` words
const _: () = assert!(5 <= dkrt_abi::DESCRIBE_WORDS);

/// What the MODULES reply says of the machines of module record `owner` (1 ..): the voice rows it owns (mask), its machine types (the machine rows of the registry, then
/// the types of its voice rows that no machine row names: a DSP-only module, at most 8) and the guard's counts for them (the export `dk_machines_module_info`). The rows and types
/// are one published entry (`published::publish`), copied in one section; the guard's counts are read after.
pub fn module_info<C: CoreApi>(core: &C, owner: u8) -> ModuleMachines {
    if owner == 0 || owner as usize > REC_MAX {
        return ModuleMachines::default();
    }
    let e = VIEW.with(core, |v| v[owner as usize - 1]);
    let (nt, types) = (e.nt as usize, e.types);
    let mut faults = 0u32;
    let mut off = false;
    let mut j = 0;
    while j < nt {
        faults = faults.wrapping_add(crate::voices::voice_faults::faults(types[j] as u32));
        off |= crate::voices::voice_faults::disabled(types[j] as u32);
        j += 1;
    }
    ModuleMachines {
        rows: e.rows,
        nt: nt as u32,
        types,
        faults,
        guard_off: off as u32,
    }
}

/// The words the MODULES reply carries for module record `owner` (1 ..), the `Describe` of the service. Five words: the voice rows it owns (mask); the guard's fault count for its
/// types; its number of machine types `nt` (bits 0 to 7) with bit 8 set when the guard switched one off; its types 0 to 3 and types 4 to 7 (one byte each, type `i` in byte `i % 4`
/// counted from the least significant). A module with nothing of this (no voice row, no type, no fault) gets no word, so the reply has no section for it. It runs on the
/// MODULES command handler's task, outside the owner: it reads only the published view (`VIEW`) and the guard's words.
pub fn describe<C: CoreApi>(core: &C, owner: u8, out: &mut WordSink) {
    if owner == 0 || owner as usize > dkrt_abi::REC_CEIL {
        return;
    }
    let m = module_info(core, owner);
    if m.rows == 0 && m.nt == 0 && m.faults == 0 && m.guard_off == 0 {
        return;
    }
    let pack = |lo: usize| {
        let mut w = 0u32;
        let mut i = 0;
        while i < 4 {
            w |= (m.types[lo + i] as u32) << (8 * i as u32);
            i += 1;
        }
        w
    };
    out.push(m.rows);
    out.push(m.faults);
    out.push(m.nt | (m.guard_off << 8));
    out.push(pack(0));
    out.push(pack(4));
}
