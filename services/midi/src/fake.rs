//! A made firmware for the unit tests: the parameter rows, the parameter sets of the codes and what was called.
use crate::control_word::ControlWord;
use crate::held_keys::KeyIds;
use crate::mappings::Mappings;
use crate::panel::Panel;
use crate::stock_call::{Firmware, Set, StockCall};
use crate::{Host, StockRow};
use dkrt_abi::binding::TargetId;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::provider::Status;
use dkrt_sdk::shortcuts::ACTION_LABEL_BYTES;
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
    pub word: &'static ControlWord,
    pub now: Cell<u32>,
    /// Whether a parameter page is open, its track and the code of each knob.
    pub page_open: Cell<bool>,
    pub track: Cell<u32>,
    pub number: Cell<u32>,
    pub codes: RefCell<[u32; 8]>,
    /// The module parameters in their order.
    pub parameters: RefCell<Vec<TargetId>>,
    /// Those of them that are settings.
    pub settings: RefCell<Vec<TargetId>>,
    /// The ticks of each pulse of the light.
    pub pulses: RefCell<Vec<u32>>,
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
            word: Box::leak(Box::new(ControlWord::new())),
            now: Cell::new(1000),
            page_open: Cell::new(true),
            track: Cell::new(0),
            number: Cell::new(0),
            codes: Default::default(),
            parameters: Default::default(),
            settings: Default::default(),
            pulses: Default::default(),
        }
    }
}

impl FakeFirmware {
    /// A stock knob at `code` with its row, set by the Sound set.
    pub fn knob(&self, code: u32, owner: u32) {
        let mut row: StockRow = [0; 13];
        (row[0], row[1], row[6], row[7]) = (owner, code, 0x4a_ffff, 1);
        let row: &'static StockRow = Box::leak(Box::new(row));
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
    fn word(&self) -> &'static ControlWord {
        self.word
    }

    fn key_routine(&self) -> u32 {
        0x4000_1000
    }

    fn setting(&self, p: TargetId, label: &mut [u8; ACTION_LABEL_BYTES]) -> bool {
        label[..5].copy_from_slice(b"Morph");
        self.settings.borrow().contains(&p)
    }

    fn next_parameter(&self, p: &mut TargetId) -> bool {
        let all = self.parameters.borrow();
        let next = match all.iter().position(|id| id == p) {
            Some(at) => at + 1,
            None => 0,
        };
        let Some(id) = all.get(next) else {
            return false;
        };
        *p = *id;
        true
    }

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

/// The keys of the made device, as the Digitakt II has them.
pub const KEYS: KeyIds = KeyIds {
    first_push: 41,
    no: 12,
};

impl Panel for FakeFirmware {
    fn now(&self) -> u32 {
        self.now.get()
    }

    fn keys<C: CoreApi>(&self, _: &C) -> Option<KeyIds> {
        Some(KEYS)
    }

    fn open_page<C: CoreApi>(&self, _: &C) -> Option<usize> {
        self.page_open.get().then_some(1)
    }

    fn page_track(&self, _: usize) -> u32 {
        self.track.get()
    }

    fn page_number(&self, _: usize) -> u32 {
        self.number.get()
    }

    fn page_code(&self, _: usize, knob: u32) -> u32 {
        self.codes.borrow()[knob as usize]
    }

    fn light<C: CoreApi>(&self, _: &C, ticks: u32) {
        self.pulses.borrow_mut().push(ticks);
    }
}

/// The control of a message that is one by itself.
pub fn control(message: [u8; 3]) -> crate::source::Control {
    crate::source::Sources::new()
        .read(message)
        .expect("a control")
}
