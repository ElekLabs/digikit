//! `BootSummary`: the boot record the resident core keeps (`DKRT_BOOT`, version 2): what the boot found and decided, and the counters of the live jobs. It holds no per-module
//! row: a module's row is in its `ModuleEntry`, and `DkrtBootInfo` (the C view `dkrt_boot_info` fills, with the rows) is built from the entries. The fields before `loaded` and after
//! `ui_reached` keep the order of `DkrtBootInfo` so that a reader of the scalars finds them in the same order.

#[repr(C)]
#[derive(Clone, Copy)]
pub struct BootSummary {
    /// 'DKBT'
    pub magic: u32,
    /// 2: the rows are not here.
    pub version: u32,
    /// 1 when this boot loaded nothing because of safe mode
    pub safe: u32,
    /// SAFE_* why
    pub reason: u32,
    /// the boot counter as the record held it at the start of this boot
    pub counter: u32,
    /// sequence number of the record in use (0: no valid record)
    pub seq: u32,
    /// which copy held it (0 = A, 1 = B)
    pub copy: u32,
    /// modules selected
    pub count: u32,
    /// how many of them loaded without an error
    pub loaded: u32,
    /// 1 once the UI loop has run
    pub ui_reached: u32,
    /// CORE_* why the resident core runs alone
    pub core_cause: u32,
    /// 1 once the boot counter is back to 0
    pub stable: u32,
    /// modules taken down since the boot
    pub unloads: u32,
    /// reloads that finished since the boot
    pub reloads: u32,
    /// 1 once the runtime memory guard audit found a broken guard
    pub memory_damaged: u32,
    /// the length of the system package block RuntimeMemory has claimed
    pub package_block_bytes: u32,
    /// 1 once RuntimeMemory has claimed the arena from the firmware heap
    pub memory_on_heap: u32,
    /// the firmware heap's bytes in all at the latest walk
    pub heap_total: u32,
    /// the firmware heap's free bytes at the latest walk
    pub heap_free: u32,
    /// the largest free block of the firmware heap at the latest walk
    pub heap_largest: u32,
    /// 1 once the boot's load loop is over: an index of the selection that has no record by then did not get one (`LoadsView`)
    pub settled: u32,
}

/// The bytes of a `BootSummary`.
pub const SUMMARY_BYTES: usize = 21 * 4;

const _: () = assert!(core::mem::size_of::<BootSummary>() == SUMMARY_BYTES);

impl BootSummary {
    /// "DKBT": the magic the boot sets first.
    pub const MAGIC: u32 = 0x444b_4254;

    pub const fn zero() -> BootSummary {
        BootSummary {
            magic: 0,
            version: 2,
            safe: 0,
            reason: 0,
            counter: 0,
            seq: 0,
            copy: 0,
            count: 0,
            loaded: 0,
            ui_reached: 0,
            core_cause: 0,
            stable: 0,
            unloads: 0,
            reloads: 0,
            memory_damaged: 0,
            package_block_bytes: 0,
            memory_on_heap: 0,
            heap_total: 0,
            heap_free: 0,
            heap_largest: 0,
            settled: 0,
        }
    }
}
