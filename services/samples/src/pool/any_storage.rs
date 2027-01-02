//! `AnyStorage`: which of the three storages holds the sample data, chosen once at `start`. `on_storage!` calls the one that was chosen
//! through `Storage` (`storage.rs`), so nothing else asks which it is.
use crate::pool::file_storage::StepStorage;
use crate::pool::stock_pool::StockPool;
use crate::pool::storage::Tracked;
use crate::pool::store_pool::StorePool;
use dkrt_abi::core_api::CoreApi;

// One storage lives in the owner for the life of the service; there is no allocator to box the store.
#[allow(clippy::large_enum_variant)]
pub(crate) enum AnyStorage<M: StepStorage> {
    /// The stock sample pool; without its adapter in the image it refuses every load.
    Stock(Tracked<StockPool>),
    /// The pool over the image's sound memory.
    Memory(Tracked<M>),
    /// A platform host's SampleStore.
    Store(StorePool),
}

impl<M: StepStorage> AnyStorage<M> {
    /// The SampleStore the image's `dsp_host` offers (with the file reader), else the file's sound memory, else the stock pool. The
    /// choice follows the part, not the kind of the host.
    pub(crate) fn choose<C: CoreApi>(core: &C, memory: Option<M>) -> Self {
        if let Some(store) = StorePool::from_info(core) {
            return AnyStorage::Store(store);
        }
        match memory {
            Some(memory) => AnyStorage::Memory(Tracked(memory)),
            // SAFETY: the table of the image holds the addresses of the adapter's functions
            None => AnyStorage::Stock(Tracked(unsafe { StockPool::from_info(core) })),
        }
    }
}

impl<M: StepStorage> AnyStorage<M> {
    /// The work of a storage that runs outside the owner. Only the stock pool has some: its adapter reports by events, which reach the
    /// owner at once while it is idle. It is an associated function because no owner is entered yet; an image that has the adapter's
    /// table is one whose storage is the stock pool, and on any other the adapter is empty.
    pub(crate) fn pre_tick<C: CoreApi>(core: &C, phase: u32) {
        // SAFETY: the table of the image holds the addresses of the adapter's functions
        unsafe { StockPool::from_info(core) }.pre_tick(phase)
    }
}

/// `$call` on the storage that `$held` holds, named `$storage`.
macro_rules! on_storage {
    ($held:expr, $storage:ident => $call:expr) => {
        match $held {
            $crate::pool::any_storage::AnyStorage::Stock($storage) => $call,
            $crate::pool::any_storage::AnyStorage::Memory($storage) => $call,
            $crate::pool::any_storage::AnyStorage::Store($storage) => $call,
        }
    };
}
pub(crate) use on_storage;
