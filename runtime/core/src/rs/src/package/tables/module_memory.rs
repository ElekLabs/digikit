/// Whether a 32-bit word points into the memory of a loaded module (T5). A row points only at service or platform memory (decision F of docs/plans/extensibility.md), so a word that
/// does is a service that did not copy what the firmware reads; the writer refuses it in a host or debug build.
pub(crate) trait ModuleMemory {
    fn holds(&self, word: u32) -> bool;
}

/// The loaded modules of the resident state: each record in use gives the range `base` up to `base + size`.
pub(crate) struct ResidentModules;

impl ModuleMemory for ResidentModules {
    fn holds(&self, word: u32) -> bool {
        crate::package::resident::state::st()
            .modules
            .iter()
            .any(|m| m.used != 0 && word >= m.base && word - m.base < m.size)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::package::resident::state::st;

    #[test]
    fn a_word_is_in_a_module_when_it_lies_in_the_range_of_a_record_in_use() {
        let _g = crate::test_lock::LOCK
            .lock_with_package()
            .unwrap_or_else(|e| e.into_inner());
        let state = st();
        let saved = state.modules[2];
        state.modules[2].used = 1;
        state.modules[2].base = 0x4000;
        state.modules[2].size = 0x100;
        let m = ResidentModules;
        assert!(m.holds(0x4000) && m.holds(0x40ff));
        assert!(
            !m.holds(0x3fff) && !m.holds(0x4100),
            "the edges are outside"
        );
        state.modules[2].used = 0;
        assert!(!m.holds(0x4000), "a record not in use holds nothing");
        state.modules[2] = saved;
    }
}
