//! [`DeclaredFake`]: the declarations a [`crate::FakeCore`] answers `CoreApi::declared_machine` and its siblings with: made entries by the module they are of.
use dkrt_abi::declared::{
    DeclaredCounts, DeclaredEffect, DeclaredMachine, DeclaredPage, DeclaredParameter,
};
use dkrt_sdk::{E_NOT_FOUND, OK};

/// The declaration of one made module, its tables in table order.
#[derive(Clone, Default)]
pub struct DeclaredFake {
    pub machines: Vec<DeclaredMachine>,
    pub effects: Vec<DeclaredEffect>,
    pub parameters: Vec<DeclaredParameter>,
    pub pages: Vec<DeclaredPage>,
}

impl DeclaredFake {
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
