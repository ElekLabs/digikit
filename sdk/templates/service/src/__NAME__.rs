//! The owner [`__CAMEL__`]: which module holds which item of the pool. Its state is private and changes through `claim` and `release`; the `Provider`, `Records` and `Query` parts
//! are one block each.
use crate::records::{key_of, validate};
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::provider::query_list::{ListItem, ListReply, ListRequest, LocalKind, Q_LIST};
use dkrt_abi::provider::{Consumer, ConsumerId, Provider, Query, Records, Status};
use dkrt_abi::service::Problem;
use dkrt_sdk::records::KIND___UPPER___ITEM;
use dkrt_sdk::{E_FORMAT, E_NOT_FOUND, E_POOL};

/// The size of the pool `items`; the suite compares it with the limit in `dks/module.toml`.
const ITEMS: usize = 4;

/// One item of the pool: the module that holds it and the key of its record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Item {
    module: ConsumerId,
    key: u32,
}

/// The owner object: the items that the modules hold.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct __CAMEL__ {
    items: [Option<Item>; ITEMS],
}

impl __CAMEL__ {
    /// Give `module` the item `key`. An item that the module holds already stays as it is; a full pool is refused and nothing changes.
    fn claim(&mut self, module: ConsumerId, key: u32) -> Result<(), Status> {
        let item = Some(Item { module, key });
        if self.items.contains(&item) {
            return Ok(());
        }
        let free = self.items.iter_mut().find(|i| i.is_none()).ok_or(E_POOL)?;
        *free = item;
        Ok(())
    }

    /// Take back every item of `module`. Safe to repeat.
    fn release(&mut self, module: ConsumerId) {
        for item in &mut self.items {
            if item.is_some_and(|i| i.module == module) {
                *item = None;
            }
        }
    }
}

impl<C: CoreApi> Provider<C> for __CAMEL__ {
    /// The file's `init`, before the declarations: make the object. No module is attached yet.
    fn start_in(_core: &C, slot: &mut core::mem::MaybeUninit<__CAMEL__>) -> Result<(), Status> {
        slot.write(__CAMEL__::default());
        Ok(())
    }

    /// A module went down: give its items back.
    fn detach(&mut self, _core: &C, consumer: ConsumerId) {
        self.release(consumer);
    }
}

impl<C: CoreApi> Records<C> for __CAMEL__ {
    fn validate(kind: u32, bodies: &[&[u8]], report: &mut dyn FnMut(Problem)) {
        validate(kind, bodies, report)
    }

    /// One record claims one item for its module.
    fn apply(
        &mut self,
        _core: &C,
        _kind: u32,
        body: &[u8],
        consumer: &Consumer<'_>,
    ) -> Result<(), Status> {
        self.claim(consumer.id(), key_of(body).ok_or(E_FORMAT)?)
    }
}

/// The resident query: `Q_LIST` answers who holds what, one item for each held place of the pool.
impl<C: CoreApi> Query<C> for __CAMEL__ {
    fn query(&self, _core: &C, op: u32, req: &[u8], reply: &mut [u8]) -> Result<usize, Status> {
        if op != Q_LIST {
            return Err(E_NOT_FOUND);
        }
        let held = self.items.iter().flatten().map(|item| ListItem {
            key: item.key,
            kind: KIND___UPPER___ITEM as LocalKind,
            consumer: item.module.get(),
            body: &[],
        });
        ListReply::new(reply)?.fill(&ListRequest::parse(req)?, held)
    }
}

#[cfg(test)]
mod tests;
