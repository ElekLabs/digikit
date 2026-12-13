//! The owner `LocalCount`: what the consumers that came up hold, counted. Private state; the `Provider` and `Records` parts are one block each.
use crate::records::{self, key_of};
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::provider::{Consumer, ConsumerId, Provider, Records, Status};
use dkrt_abi::service::Problem;
use dkrt_sdk::E_FORMAT;

/// The most items the service remembers (the `counts` pool of its manifest has the same limit).
const ITEMS: usize = 4;

/// The key of the one item that makes the service panic, on purpose: an out-of-bounds index, the bounds-check panic of a real service bug. The device test
/// `runtime/core/tests/diag/service-panic.device.test.ts` loads `test/local-count-poison`, which emits it, to prove that a panic in service code ends in the runtime's
/// panic record and safe mode (the service files are built with `-Cpanic=immediate-abort`, so the panic is a `trap #7`).
pub const POISON_KEY: u32 = 0xdead_beef;

/// The owner object: the items of the consumers that are up, as (consumer id, key) pairs.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct LocalCount {
    items: [(u8, u32); ITEMS],
}

impl LocalCount {
    /// The items held now.
    pub fn held(&self) -> usize {
        self.items.iter().filter(|i| i.0 != 0).count()
    }

    /// The key of the item the consumer `id` holds, if any.
    pub fn key_of(&self, id: u8) -> Option<u32> {
        self.items.iter().find(|i| i.0 == id).map(|i| i.1)
    }
}

impl<C: CoreApi> Provider<C> for LocalCount {
    fn start_in(_core: &C, slot: &mut core::mem::MaybeUninit<LocalCount>) -> Result<(), Status> {
        slot.write(LocalCount::default());
        Ok(())
    }

    fn detach(&mut self, _core: &C, consumer: ConsumerId) {
        for item in self.items.iter_mut().filter(|i| i.0 == consumer.get()) {
            *item = (0, 0);
        }
    }
}

impl<C: CoreApi> Records<C> for LocalCount {
    fn validate(kind: u32, bodies: &[&[u8]], report: &mut dyn FnMut(Problem)) {
        records::validate(kind, bodies, report)
    }

    fn apply(
        &mut self,
        _core: &C,
        _kind: u32,
        body: &[u8],
        consumer: &Consumer<'_>,
    ) -> Result<(), Status> {
        let key = key_of(body).ok_or(E_FORMAT)?;
        if key == POISON_KEY {
            // a bounds check that fails at run time (the index is not known to the compiler)
            let at = core::hint::black_box(self.items.len() + 3);
            return Err(self.items[at].0 as Status);
        }
        let free = self.items.iter_mut().find(|i| i.0 == 0).ok_or(E_FORMAT)?;
        *free = (consumer.id().get(), key);
        Ok(())
    }
}
