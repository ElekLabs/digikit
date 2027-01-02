//! `Backing`: which of the three storages holds the sample data, chosen once at `start`. `on_storage!` calls the one that was chosen
//! through `Storage` (`storage.rs`), so nothing else asks which it is.
use crate::pool::file_storage::FileStorage;
use crate::pool::stock_pool::StockPool;
use crate::pool::storage::Tracked;
use crate::pool::store_pool::StorePool;
use dkrt_abi::core_api::CoreApi;

// One storage lives in the owner for the life of the service; there is no allocator to box the store.
#[allow(clippy::large_enum_variant)]
pub(crate) enum Backing<M: FileStorage> {
    /// The stock sample pool; without its adapter in the image it refuses every load.
    Stock(Tracked<StockPool>),
    /// The pool over the image's sound memory.
    Memory(Tracked<M>),
    /// A platform host's SampleStore.
    Store(StorePool),
}

impl<M: FileStorage> Backing<M> {
    /// The SampleStore the image's `dsp_host` offers (with the file reader), else the file's sound memory, else the stock pool. The
    /// choice follows the part, not the kind of the host.
    pub(crate) fn choose<C: CoreApi>(core: &C, memory: Option<M>) -> Self {
        if let Some(store) = StorePool::from_info(core) {
            return Backing::Store(store);
        }
        match memory {
            Some(memory) => Backing::Memory(Tracked(memory)),
            // SAFETY: the table of the image holds the addresses of the adapter's functions
            None => Backing::Stock(Tracked(unsafe { StockPool::from_info(core) })),
        }
    }
}

/// `$call` on the storage that `$backing` holds, named `$storage`.
macro_rules! on_storage {
    ($backing:expr, $storage:ident => $call:expr) => {
        match $backing {
            $crate::pool::backing::Backing::Stock($storage) => $call,
            $crate::pool::backing::Backing::Memory($storage) => $call,
            $crate::pool::backing::Backing::Store($storage) => $call,
        }
    };
}
pub(crate) use on_storage;
