//! Test only: blocks of host memory that stand in for a module's arena block, with its record enrolled.

use super::{index, reset_providers, ModuleRecord, RecordBlock};
use crate::package::loader::Block;
use dkrt_abi::dev_addr::DevAddr;
use dkrt_abi::module::Module;

/// Every record unused: the providers' and the module index's.
pub(crate) unsafe fn reset() {
    reset_providers();
    index().reset();
}

/// A block for module `rec` of `image` bytes of image and bss, with a settings part when `ui` gives its (size, alignment), its record enrolled. The memory is leaked: a stale
/// pointer of a finished test stays readable. Returns the block.
pub(crate) unsafe fn enroll_host_block(
    rec: usize,
    image: u32,
    ui: Option<(usize, usize)>,
) -> Block {
    let layout = RecordBlock::new(image, ui);
    let words = (layout.bytes() as usize).div_ceil(8);
    let mem: &'static mut [u64] = Vec::leak(vec![0u64; words]);
    let addr = DevAddr::of_static_slice(mem as *const [u64]);
    // the block is leaked, so it lives as long as a static: it has one device address in every test's map
    let blk = Block {
        ptr: mem.as_mut_ptr() as *mut u8,
        addr,
    };
    let laid = layout.lay(blk);
    ModuleRecord::init_at(laid.record, rec, blk.addr.get(), layout, None);
    index().enroll(rec, laid.record);
    blk
}

/// The `Module` of record `rec` to set up by hand: a service file's cell, or the record's entry, which a host block enrolls first when the module has none. A test that used to write the resident's table
/// writes this.
pub(crate) unsafe fn test_module(rec: usize) -> &'static mut Module {
    if rec >= dkrt_abi::PROVIDER_BASE {
        return super::provider_cells(rec).0;
    }
    if index().get(rec).is_none() {
        enroll_host_block(rec, 16, None);
    }
    super::module_mut(rec).expect("the record was just enrolled")
}
