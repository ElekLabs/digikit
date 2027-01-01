//! A made-up store for the tests: one service's rows as plain data, behind the real part table and provider handle.
use super::Stores;
use core::mem::MaybeUninit;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::parameter::{
    ParameterInfo, ParameterPlace, ParameterRange, RowCode, Track, SCOPE_TRACK,
};
use dkrt_abi::provider::{
    ConsumerId, DeviceKnobStore, ParameterStore, Provider, ProviderHandle, Status,
};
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

/// The device knobs of the made-up store: these items, at code `KNOB_CODE` plus the item, and none of them on `OTHER_MACHINE`.
pub(crate) const KNOB_ITEMS: [u32; 2] = [3, 8];
pub(crate) const KNOB_CODE: u32 = 300;

thread_local! {
    /// The facts that the made-up store of knobs has given.
    pub(crate) static DESCRIBED: core::cell::Cell<u32> = const { core::cell::Cell::new(0) };
}

struct DeviceKnobs;

impl<C: CoreApi> Provider<C> for DeviceKnobs {
    fn start_in(_: &C, slot: &mut MaybeUninit<DeviceKnobs>) -> Result<(), Status> {
        slot.write(DeviceKnobs);
        Ok(())
    }
    fn detach(&mut self, _: &C, _: ConsumerId) {}
    fn stop(&mut self, _: &C) {}
}

impl<C: CoreApi> DeviceKnobStore<C> for DeviceKnobs {
    fn next(&mut self, _: &C, after: Option<u32>) -> Result<u32, Status> {
        let next = KNOB_ITEMS
            .iter()
            .find(|&&item| after.is_none_or(|a| item > a));
        next.copied().ok_or(E_NOT_FOUND)
    }

    fn knob(
        &mut self,
        _: &C,
        item: u32,
        track: Option<Track>,
        info: &mut ParameterInfo,
    ) -> Result<RowCode, Status> {
        if !KNOB_ITEMS.contains(&item) || track.is_some_and(|t| t.0 == OTHER_MACHINE) {
            return Err(E_NOT_FOUND);
        }
        info.scope = SCOPE_TRACK;
        info.range.def = ROW_DEF;
        DESCRIBED.set(DESCRIBED.get() + 1);
        Ok(RowCode(KNOB_CODE + item))
    }

    fn code(&mut self, _: &C, item: u32, track: Option<Track>) -> Result<RowCode, Status> {
        if !KNOB_ITEMS.contains(&item) || track.is_some_and(|t| t.0 == OTHER_MACHINE) {
            return Err(E_NOT_FOUND);
        }
        Ok(RowCode(KNOB_CODE + item))
    }
}

/// The table of the running services `made`; a service without the part stands first.
pub(crate) fn stores(made: &[Made]) -> Stores {
    with(made, false)
}

/// As `stores`, with the service of the device's knobs when `knobs`.
pub(crate) fn with(made: &[Made], knobs: bool) -> Stores {
    of(
        made,
        knobs.then_some(RowBuilder::<DeviceKnobs>::device_knobs),
    )
}

/// As `with` and `knobs`, by a service built before the store had `code`.
pub(crate) fn with_old_knobs(made: &[Made]) -> Stores {
    of(made, Some(RowBuilder::<DeviceKnobs>::device_knobs_v1))
}

type Adopt = fn(RowBuilder<DeviceKnobs>) -> RowBuilder<DeviceKnobs>;

fn of(made: &[Made], knobs: Option<Adopt>) -> Stores {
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
    if let Some(adopt) = knobs {
        let row = adopt(RowBuilder::<DeviceKnobs>::new("device-knobs")).start(core);
        rows.push(row.expect("a row").handle());
    }
    Stores::new(ServiceTable::new(rows.leak(), core))
}
