//! [`DeclaredFake`]: the declarations a [`crate::FakeCore`] answers `CoreApi::declared_machine` and its siblings with, by the module they are of: made entries, or the entries
//! of a module's image as the system package decodes them ([`DeclaredFake::decode`]).
use dkrt_abi::declared::{
    DeclaredCounts, DeclaredEffect, DeclaredMachine, DeclaredPage, DeclaredParameter,
};
use dkrt_sdk::{E_NOT_FOUND, OK};
use module_tables::{LoadedModule, ModuleDeclaration, Placed, Refusal};
use std::ptr::NonNull;

/// The declaration of one made module, its tables in table order.
#[derive(Clone, Default)]
pub struct DeclaredFake {
    pub machines: Vec<DeclaredMachine>,
    pub effects: Vec<DeclaredEffect>,
    pub parameters: Vec<DeclaredParameter>,
    pub pages: Vec<DeclaredPage>,
}

impl DeclaredFake {
    /// The entries of the module placed at `base` as the whole `image`, with the `EXPORTS` items `exports` of its header table, by the reader and the decode of the system
    /// package. A module without tables has none.
    pub fn decode(base: u32, image: &mut [u8], exports: &[u8]) -> Result<DeclaredFake, Refusal> {
        let len = image.len() as u32;
        let at = NonNull::new(image.as_mut_ptr()).expect("an image");
        // SAFETY: `at` is `len` readable bytes until this function returns, and the view is dropped before
        let memory: LoadedModule<Placed> = unsafe { LoadedModule::placed(at, base, len) };
        let mut out = DeclaredFake::default();
        let Some(view) = ModuleDeclaration::read(memory, exports)? else {
            return Ok(out);
        };
        let counts = view.counts();
        for i in 0..u32::from(counts.machines) {
            let mut entry = DeclaredMachine::EMPTY;
            view.machine(i, &mut entry).expect("judged at the read");
            out.machines.push(entry);
        }
        for i in 0..u32::from(counts.effects) {
            let mut entry = DeclaredEffect::EMPTY;
            view.effect(i, &mut entry).expect("judged at the read");
            out.effects.push(entry);
        }
        for i in 0..u32::from(counts.parameters) {
            let mut entry = DeclaredParameter::EMPTY;
            view.parameter(i, &mut entry).expect("judged at the read");
            out.parameters.push(entry);
        }
        for i in 0..u32::from(counts.pages) {
            let mut entry = DeclaredPage::EMPTY;
            view.page(i, &mut entry).expect("judged at the read");
            out.pages.push(entry);
        }
        Ok(out)
    }

    /// What the module's commit is told (`ModuleCommitCtx::declared`).
    pub fn counts(&self) -> DeclaredCounts {
        DeclaredCounts {
            machines: self.machines.len() as u16,
            effects: self.effects.len() as u16,
            parameters: self.parameters.len() as u16,
            pages: self.pages.len() as u16,
        }
    }
}

/// Copy entry `index` of `table` into `out`, as the core does.
pub(crate) fn copy<T: Copy>(table: Option<&[T]>, index: u32, out: &mut T) -> i32 {
    match table.and_then(|t| t.get(index as usize)) {
        Some(entry) => {
            *out = *entry;
            OK
        }
        None => E_NOT_FOUND,
    }
}
