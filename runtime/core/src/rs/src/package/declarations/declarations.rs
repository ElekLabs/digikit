//! [`Declarations`]: the checked view of each loaded module's declaration tables (`module_tables::Parts` of its placed `ModuleDeclaration`), by module record. It holds no entry
//! and no text: an entry is read from the module's image when it is asked for, so nothing may ask after `withdraw`. Two owners keep that: the loader withdraws a record before
//! it frees the record's block, and the declarations are the UI task's alone, so no read is under way when `withdraw` runs.

use crate::package::unplaced::Unplaced;
use core::ptr::NonNull;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::declared::DeclaredCounts;
use dkrt_abi::image::{BaseRelocations, Head};
use dkrt_abi::PROVIDER_BASE;
use dkrt_sdk::{E_FORMAT, E_NOT_FOUND, OK};
use module_tables::{LoadedModule, ModuleDeclaration, Parts, Refusal, Wanted};

pub(super) struct Declarations {
    held: [Option<Parts>; PROVIDER_BASE],
}

impl Declarations {
    /// All zero is empty.
    pub(super) const fn new() -> Declarations {
        Declarations {
            held: [None; PROVIDER_BASE],
        }
    }

    /// Read and check the tables of the module in record `rec`, whose image is the `len` bytes at `image`, placed at `base`, with the `EXPORTS` items `exports` of its header
    /// table, and hold the view of them. A module without tables, or a record past the modules, holds nothing. A refusal is logged once and returned.
    ///
    /// # Safety
    /// The image stays readable until `withdraw(rec)`.
    pub(super) unsafe fn admit<C: CoreApi>(
        &mut self,
        core: &C,
        rec: usize,
        image: NonNull<u8>,
        base: u32,
        len: u32,
        exports: &[u8],
    ) -> Result<(), i32> {
        let memory = LoadedModule::<Unplaced>::placed(image, base, len);
        let held = ModuleDeclaration::read(memory, exports)
            .map(|declaration| self.hold(rec, declaration.map(|d| d.parts())));
        logged(core, rec, held)
    }

    /// Would `admit` take the tables of a file about to replace the module in record `rec`? Judged over the file's unplaced image; nothing is held or changed.
    ///
    /// # Safety
    /// `head` and `sections` of `dkrt_abi::image` accepted the file at `file`, which stays readable for the call.
    pub(super) unsafe fn would_admit<C: CoreApi>(
        core: &C,
        rec: usize,
        file: *const u8,
        head: &Head,
        exports: &[u8],
    ) -> Result<(), i32> {
        let image = NonNull::new_unchecked(file.add(head.image_off as usize) as *mut u8);
        let memory = LoadedModule::staged(
            image,
            head.image_size,
            head.image_size + head.bss,
            Unplaced::new(BaseRelocations::of(file, head)),
        );
        let judged = ModuleDeclaration::read(memory, exports).map(|_| ());
        logged(core, rec, judged)
    }

    /// The module in record `rec` failed to load or is gone.
    pub(super) fn withdraw(&mut self, rec: usize) {
        self.hold(rec, None);
    }

    /// What the commit of the module in record `rec` is told; all 0 for a module without tables.
    pub(super) fn counts(&self, rec: usize) -> DeclaredCounts {
        self.view(rec)
            .map_or_else(DeclaredCounts::default, |d| d.counts())
    }

    /// Entry `index` of the module `owner` (record index + 1), copied into `out`.
    pub(super) fn entry(&self, owner: u8, index: u32, out: Wanted<'_>) -> i32 {
        let found = usize::from(owner)
            .checked_sub(1)
            .and_then(|rec| self.view(rec));
        match found.map(|d| d.entry(index, out)) {
            Some(Ok(())) => OK,
            // gone, never declared, past the count, or damaged by its module since the load
            _ => E_NOT_FOUND,
        }
    }

    /// What the module in record `rec` declares from now on; `None` for a module without tables. A record past the modules holds nothing.
    fn hold(&mut self, rec: usize, declaration: Option<Parts>) {
        if let Some(slot) = self.held.get_mut(rec) {
            *slot = declaration;
        }
    }

    /// The view of the module in record `rec`, rebuilt from what is held.
    fn view(&self, rec: usize) -> Option<ModuleDeclaration<Unplaced>> {
        let parts = (*self.held.get(rec)?)?;
        // SAFETY: the parts of a view `admit` read, whose image is there until `withdraw`, which no call runs beside.
        Some(unsafe { ModuleDeclaration::from_parts(parts) })
    }
}

/// `result`, with its refusal logged for the module in record `rec` and made the load's status.
fn logged<C: CoreApi>(core: &C, rec: usize, result: Result<(), Refusal>) -> Result<(), i32> {
    result.map_err(|refusal| {
        let [table, entry, reason] = refusal.log_args();
        // SAFETY: a log record of plain words.
        unsafe {
            core.log(
                dkrt_sdk::logk::DECLARATION_REFUSED,
                dkrt_sdk::logk::F_ERROR,
                [rec as u32 + 1, table, entry, reason, 0],
            )
        };
        E_FORMAT
    })
}

#[cfg(test)]
mod tests;
