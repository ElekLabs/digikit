//! The owner `__CAMEL__`: what the consumers that came up hold, counted. Its state is private and changes through its methods; the `Provider` and `Records` parts are one block each.
use crate::validate::{key_of, validate};
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::provider::{Consumer, ConsumerId, Provider, Query, Records, Status};
use dkrt_abi::service::Problem;
use dkrt_sdk::{E_FORMAT, E_NOT_FOUND, E_POOL};

/// The most items the service holds (the `items` pool of its manifest has the same limit).
const ITEMS: usize = 4;

/// The owner object: the items of the consumers that are up, as (consumer id, key) pairs; a consumer id of 0 is a free place.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct __CAMEL__ {
    items: [(u8, u32); ITEMS],
}

impl __CAMEL__ {
    /// The items held now.
    pub fn held(&self) -> usize {
        self.items.iter().filter(|i| i.0 != 0).count()
    }

    /// The key of the first item the consumer `id` holds, if any.
    pub fn key_of(&self, id: u8) -> Option<u32> {
        self.items.iter().find(|i| i.0 == id).map(|i| i.1)
    }
}

impl<C: CoreApi> Provider<C> for __CAMEL__ {
    /// The file's `init`, before the declarations: make the object. No consumer is attached yet.
    fn start_in(_core: &C, slot: &mut core::mem::MaybeUninit<__CAMEL__>) -> Result<(), Status> {
        slot.write(__CAMEL__::default());
        Ok(())
    }

    /// A consumer went down: give its items back. Safe to repeat.
    fn detach(&mut self, _core: &C, consumer: ConsumerId) {
        for item in self.items.iter_mut().filter(|i| i.0 == consumer.get()) {
            *item = (0, 0);
        }
    }
}

impl<C: CoreApi> Records<C> for __CAMEL__ {
    fn validate(kind: u32, bodies: &[&[u8]], report: &mut dyn FnMut(Problem)) {
        validate(kind, bodies, report)
    }

    /// Take the item of one record for its consumer. Told again of an item the consumer holds, it does nothing; a full pool is refused by name and changes nothing.
    fn apply(
        &mut self,
        _core: &C,
        _kind: u32,
        body: &[u8],
        consumer: &Consumer<'_>,
    ) -> Result<(), Status> {
        let key = key_of(body).ok_or(E_FORMAT)?;
        let id = consumer.id().get();
        if self.items.contains(&(id, key)) {
            return Ok(());
        }
        let free = self.items.iter_mut().find(|i| i.0 == 0).ok_or(E_POOL)?;
        *free = (id, key);
        Ok(())
    }
}

/// The resident query part: a resident app asks the service for its items (`Q_LIST`). This one lists nothing yet; every operation answers "not found" until you give it a reply.
impl<C: CoreApi> Query<C> for __CAMEL__ {
    fn query(&self, _core: &C, _op: u32, _req: &[u8], _reply: &mut [u8]) -> Result<usize, Status> {
        Err(E_NOT_FOUND)
    }
}
