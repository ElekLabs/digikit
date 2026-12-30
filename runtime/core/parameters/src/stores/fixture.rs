//! A made-up store for the tests: one service's rows as plain data, behind the real part table and provider handle.
use super::Stores;
use core::mem::MaybeUninit;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::parameter::{ParameterPlace, ParameterRange, RowCode, Track};
use dkrt_abi::provider::{ConsumerId, ParameterStore, Provider, ProviderHandle, Status};
use dkrt_abi::service::ServiceTable;
use dkrt_sdk::E_NOT_FOUND;
use dkrt_test_support::{FakeCore, RowBuilder};

/// A track on which the made-up machine knob has no parameter: another machine is on it.
pub(crate) const OTHER_MACHINE: u32 = 5;

/// The rows of one service: those of the module of `owner` and `unit_kind`, from the code `first`.
#[derive(Clone, Copy)]
pub(crate) struct Made {
    pub owner: u8,
    pub unit_kind: u32,
    pub first: u32,
}

/// The default every made-up row holds.
pub(crate) const ROW_DEF: i32 = 10;

struct Store(Made);

std::thread_local! {
    static NEXT: core::cell::Cell<Made> = const { core::cell::Cell::new(Made { owner: 0, unit_kind: 0, first: 0 }) };
}

impl<C: CoreApi> Provider<C> for Store {
    fn start_in(_: &C, slot: &mut MaybeUninit<Store>) -> Result<(), Status> {
        slot.write(Store(NEXT.get()));
        Ok(())
    }
    fn detach(&mut self, _: &C, _: ConsumerId) {}
    fn stop(&mut self, _: &C) {}
}

impl<C: CoreApi> ParameterStore<C> for Store {
    fn row_code(
        &self,
        _: &C,
        at: &ParameterPlace,
        track: Option<Track>,
        range: &mut ParameterRange,
    ) -> Result<RowCode, Status> {
        let ours = at.owner == self.0.owner && u32::from(at.unit_kind) == self.0.unit_kind;
        if !ours || track.is_some_and(|t| t.0 == OTHER_MACHINE) {
            return Err(E_NOT_FOUND);
        }
        range.def = ROW_DEF;
        Ok(RowCode(self.0.first + u32::from(at.in_kind)))
    }
}

/// The table of the running services `made`; a service without the part stands first.
pub(crate) fn stores(made: &[Made]) -> Stores {
    // the made-up store has no statics: the lock is for the start alone
    let _start = dkrt_test_support::contract::locked();
    let core: &'static FakeCore = Box::leak(Box::new(FakeCore::new()));
    let mut rows = vec![RowBuilder::<Store>::new("plain")
        .start(core)
        .expect("a row")
        .handle()];
    rows.extend(made.iter().map(|&m| -> ProviderHandle {
        NEXT.set(m);
        RowBuilder::<Store>::new("made")
            .parameters()
            .start(core)
            .expect("a row")
            .handle()
    }));
    Stores::new(ServiceTable::new(rows.leak(), core))
}
