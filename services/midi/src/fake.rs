//! A made firmware for the unit tests: the parameter rows, the parameter sets of the codes and what was called.
use crate::mappings::Mappings;
use crate::stock_call::{Firmware, Set, StockCall};
use crate::{Host, StockRow};
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::provider::Status;
use std::boxed::Box;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::vec::Vec;

/// One call into the made firmware that writes: the set, code, raw value and track.
pub type Received = (Set, u32, i32, u32);

pub struct FakeFirmware {
    pub mappings: &'static Mappings,
    pub calls: &'static StockCall,
    /// The stock rows by code.
    pub rows: RefCell<BTreeMap<u32, &'static StockRow>>,
    /// The set of each code; a code not here is a Trig or MIDI knob.
    pub sets: RefCell<BTreeMap<u32, Set>>,
    pub machines: RefCell<BTreeMap<u32, i32>>,
    pub no_project: Cell<bool>,
    pub received: RefCell<Vec<Received>>,
    /// The codes and tracks `parameter_set` was asked for.
    pub objects: RefCell<Vec<(u32, u32)>>,
    /// Whether the count was up during each `receive`.
    pub busy_in_call: RefCell<Vec<bool>>,
}

impl Default for FakeFirmware {
    fn default() -> Self {
        FakeFirmware {
            mappings: Box::leak(Box::new(Mappings::new())),
            calls: Box::leak(Box::new(StockCall::new())),
            rows: Default::default(),
            sets: Default::default(),
            machines: Default::default(),
            no_project: Cell::new(false),
            received: Default::default(),
            objects: Default::default(),
            busy_in_call: Default::default(),
        }
    }
}

impl FakeFirmware {
    /// A stock knob at `code` with its row, set by the Sound set.
    pub fn knob(&self, code: u32, owner: u32) {
        let row: &'static StockRow = Box::leak(Box::new([owner, code, 0, 0, 0, 0, 0x4a_ffff, 1]));
        self.rows.borrow_mut().insert(code, row);
        self.sets.borrow_mut().insert(code, Set::Sound);
    }
}

impl Firmware for FakeFirmware {
    fn machine_of(&self, track: u32) -> i32 {
        self.machines.borrow().get(&track).copied().unwrap_or(-1)
    }

    fn parameter_set(&self, code: u32, track: u32) -> Result<(usize, Set), Status> {
        self.objects.borrow_mut().push((code, track));
        if self.no_project.get() {
            return Err(dkrt_sdk::proto::E_SET_NO_PROJECT);
        }
        match self.sets.borrow().get(&code) {
            Some(&set) => Ok((0x1000, set)),
            None => Err(dkrt_sdk::E_UNMAPPABLE),
        }
    }

    fn receive(&self, set: Set, _: usize, code: u32, raw: i32, track: u32) {
        self.busy_in_call.borrow_mut().push(self.calls.busy());
        self.received.borrow_mut().push((set, code, raw, track));
    }
}

impl Host for FakeFirmware {
    fn mappings(&self) -> &'static Mappings {
        self.mappings
    }

    fn calls(&self) -> &'static StockCall {
        self.calls
    }

    fn stock_row<C: CoreApi>(&self, _: &C, code: u32) -> Option<&StockRow> {
        self.rows.borrow().get(&code).copied()
    }
}
