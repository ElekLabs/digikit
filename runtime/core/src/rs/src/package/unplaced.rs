//! `Unplaced`: the relocations a staged file still has to apply, as `module-tables` reads them. A placed module has none left (`NONE`), so the directory and the declarations
//! share one reader for both.

use core::ptr::NonNull;
use dkrt_abi::image::{BaseRelocations, Head};
use module_tables::{LoadedModule, Relocations};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Unplaced(BaseRelocations);

impl Unplaced {
    pub(crate) fn new(relocations: BaseRelocations) -> Unplaced {
        Unplaced(relocations)
    }

    /// The reads of the module file at `file` with the header `head`, which is not placed yet (`LoadedModule::staged`).
    ///
    /// # Safety
    /// `head` and `sections` of `dkrt_abi::image` accepted the file, which stays readable for as long as the value, or a copy of it, is used.
    pub(in crate::package) unsafe fn staged_file(
        file: *const u8,
        head: &Head,
    ) -> LoadedModule<Unplaced> {
        let image = NonNull::new_unchecked(file.add(head.image_off as usize) as *mut u8);
        LoadedModule::staged(
            image,
            head.image_size,
            head.image_size + head.bss,
            Unplaced(BaseRelocations::of(file, head)),
        )
    }
}

impl Relocations for Unplaced {
    const NONE: Unplaced = Unplaced(BaseRelocations::NONE);

    fn bases_at(&self, offset: u32) -> u32 {
        self.0.bases_at(offset)
    }
}
