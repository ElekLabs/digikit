//! `CollectionSize`: how many machines, pages and parameters the collection of one module holds, and its bytes in the load scratch block.
use super::*;
use dkrt_abi::keys::KeysCopy;
use dkrt_svc_rows::Carver;

/// The room of one module's collection. The module's header says how many machine and parameter rows it uses (`[uses]`, `KeysCopy`): that is the room, up to the device pools. A
/// page count is no header count (a module's pages are not its page rows: it may add canvas pages), so a module that declares a machine has room for the pools' pages.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct CollectionSize {
    pub machines: usize,
    pub pages: usize,
    pub params: usize,
}

impl CollectionSize {
    /// The room a module with the header table `keys` gets (`Records::scratch_bytes`, `Records::begin`: one function, so the block is the size the collection is laid for).
    pub fn of(keys: &KeysCopy) -> CollectionSize {
        let machines = (keys.machine_rows as usize).min(MAX_M);
        CollectionSize {
            machines,
            pages: if machines == 0 { 0 } else { MAX_PG },
            params: (keys.param_rows as usize).min(MAX_PA),
        }
    }

    /// Every pool of the largest device: what a host test of the collection fills.
    pub const fn pools() -> CollectionSize {
        CollectionSize {
            machines: MAX_M,
            pages: MAX_PG,
            params: MAX_PA,
        }
    }

    /// The bytes of load scratch the collection needs.
    pub fn bytes(&self) -> usize {
        let mut sizing = Carver::sizing();
        // SAFETY: a sizing carver reads and writes nothing
        unsafe { self.lay(&mut sizing) };
        sizing.used()
    }

    /// An empty collection over the arrays taken from `carver`, in the order the sizing counts them. An array the carver has no room for is empty, so a call that
    /// needs it is refused.
    ///
    /// # Safety
    /// `carver` was made over a block that stays valid until the collection's `end` (`Carver::over_raw`).
    pub unsafe fn lay(&self, carver: &mut Carver<'static>) -> Collection {
        // all-zero bytes are a valid element of each (integers and flags)
        Collection {
            machines: carver.take::<CMachine>(self.machines),
            pages: carver.take::<CPage>(self.pages),
            params: carver.take::<CParam>(self.params),
            ..Collection::empty()
        }
    }
}
