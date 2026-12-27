//! A made-up store for the tests: one service's parameters as plain data, behind the real part table and provider handle.
use super::Stores;
use core::mem::MaybeUninit;
use dkrt_abi::binding::TargetId;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::parameter::{ParameterInfo, Row, RowCode, Track, SCOPE_KIT, SCOPE_TRACK};
use dkrt_abi::provider::{ConsumerId, ParameterStore, Provider, ProviderHandle, Status};
use dkrt_abi::service::ServiceTable;
use dkrt_sdk::E_NOT_FOUND;
use dkrt_test_support::{FakeCore, RowBuilder};

/// A track on which the made-up machine knob has no parameter: another machine is on it.
pub(crate) const OTHER_MACHINE: u32 = 5;

/// (module, item, code, scope) of each parameter.
pub(crate) type Made = &'static [(u32, u32, u32, u8)];

pub(crate) const KNOBS: Made = &[(1, 2, 100, SCOPE_TRACK), (1, 3, 101, SCOPE_TRACK)];
pub(crate) const EFFECT: Made = &[(9, 9, 200, SCOPE_KIT)];

struct Store(Made);

std::thread_local! {
    static NEXT: core::cell::Cell<Made> = const { core::cell::Cell::new(&[]) };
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
    fn find(&self, _: &C, id: TargetId) -> Option<Row> {
        let at = self.0.iter().position(|p| TargetId::new(p.0, p.1) == id)?;
        Some(Row(at as u32))
    }
    fn id_at(&self, _: &C, index: u32) -> Option<TargetId> {
        self.0.get(index as usize).map(|p| TargetId::new(p.0, p.1))
    }
    fn info(&self, _: &C, row: Row) -> ParameterInfo {
        ParameterInfo {
            max: 0x7f00,
            scope: self.0[row.0 as usize].3,
            ..ParameterInfo::EMPTY
        }
    }
    fn row_code(&self, _: &C, row: Row, track: Track) -> Result<RowCode, Status> {
        if track.0 == OTHER_MACHINE {
            return Err(E_NOT_FOUND);
        }
        Ok(RowCode(self.0[row.0 as usize].2))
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
