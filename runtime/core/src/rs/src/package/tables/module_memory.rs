/// Whether a 32-bit word points into the memory of a loaded module (T5). A row points only at service or platform memory (decision F of docs/plans/extensibility.md), so a word that
/// does is a service that did not copy what the firmware reads; the writer refuses it in a host or debug build.
pub(crate) trait ModuleMemory {
    fn holds(&self, word: u32) -> bool;
}

/// The loaded modules of the resident state: each record in use gives the range `base` up to `base + size`.
pub(crate) struct ResidentModules;

impl ModuleMemory for ResidentModules {
    fn holds(&self, word: u32) -> bool {
        (0..dkrt_abi::REC_CEIL).any(|rec| {
            let m = unsafe { crate::package::records::module(rec) };
            m.used != 0 && word >= m.base && word - m.base < m.size
        })
    }
}

#[cfg(test)]
mod tests;
