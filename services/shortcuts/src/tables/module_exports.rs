//! `ModuleExports`: the exports of the module that is attaching, found through the `EXPORTS` items of its header table (`CoreApi::header_items`: name hash and image offset, no flag
//! bits). It maps a name hash to the address of the symbol in the loaded image and knows nothing of what the symbol is.
use dkheader::table::BOOT_TABLE_MAX;
use dkheader::tag;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::provider::Status;
use dkrt_sdk::E_TABLE_FULL;

/// Bytes of one `EXPORTS` item: u32 name hash, u32 image offset, big-endian.
const ITEM_BYTES: usize = 8;

/// The `EXPORTS` items of one module, copied once, and the base its image is loaded at.
pub struct ModuleExports {
    items: [u8; BOOT_TABLE_MAX],
    count: usize,
    base: u32,
}

impl ModuleExports {
    /// The exports of the module at the selection index of the load (`CoreApi::boot_index`), whose image is at `base`. Items that do not fit the buffer are `E_TABLE_FULL`: the planner
    /// never accepts a table over the limit, so this is not the module the packer wrote.
    pub fn of<C: CoreApi>(core: &C, base: u32) -> Result<ModuleExports, Status> {
        let mut items = [0u8; BOOT_TABLE_MAX];
        let count = core
            .header_items(core.boot_index(), tag::EXPORTS, &mut items)
            .map_err(|_| E_TABLE_FULL)?;
        Ok(ModuleExports {
            items,
            count: count.min(BOOT_TABLE_MAX / ITEM_BYTES),
            base,
        })
    }

    /// The address in the loaded image of the export named by `name` (its hash), or none.
    pub fn address_of(&self, name: u32) -> Option<u32> {
        self.items
            .as_chunks::<ITEM_BYTES>()
            .0
            .iter()
            .take(self.count)
            .find_map(|item| {
                let word = |at: usize| {
                    u32::from_be_bytes([item[at], item[at + 1], item[at + 2], item[at + 3]])
                };
                (word(0) == name).then(|| self.base.wrapping_add(word(4)))
            })
    }
}
