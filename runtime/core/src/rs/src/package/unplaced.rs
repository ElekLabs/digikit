//! `Unplaced`: the relocations a staged file still has to apply, as `module-tables` reads them. A placed module has none left (`NONE`), so the directory and the declarations
//! share one reader for both.

use dkrt_abi::image::BaseRelocations;
use module_tables::Relocations;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Unplaced(BaseRelocations);

impl Unplaced {
    pub(crate) fn new(relocations: BaseRelocations) -> Unplaced {
        Unplaced(relocations)
    }
}

impl Relocations for Unplaced {
    const NONE: Unplaced = Unplaced(BaseRelocations::NONE);

    fn bases_at(&self, offset: u32) -> u32 {
        self.0.bases_at(offset)
    }
}
