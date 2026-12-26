//! A firmware that keeps one halfword for each (code, track) and records every call.
use super::ParameterFirmware;
use core::cell::RefCell;
use dkrt_abi::parameter::{RowCode, Track};
use dkrt_abi::provider::Status;
use dkrt_sdk::E_MISSING;
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Call {
    ObjectOf(u32, u32),
    Value(usize, u32),
    Set(usize, u32, i32, u32, [u32; 3]),
}

#[derive(Default)]
pub(crate) struct FakeFirmware {
    calls: RefCell<Vec<Call>>,
    values: RefCell<BTreeMap<(u32, u32), i32>>,
    no_object: bool,
    no_functions: bool,
}

impl FakeFirmware {
    /// A firmware with no object for any code.
    pub(crate) fn without_objects() -> FakeFirmware {
        FakeFirmware {
            no_object: true,
            ..FakeFirmware::default()
        }
    }

    /// A device that lacks a function of a value.
    pub(crate) fn without_functions() -> FakeFirmware {
        FakeFirmware {
            no_functions: true,
            ..FakeFirmware::default()
        }
    }

    pub(crate) fn calls(&self) -> Vec<Call> {
        self.calls.borrow().clone()
    }
}

impl ParameterFirmware for FakeFirmware {
    fn object_of(&self, code: RowCode, track: Track) -> Result<usize, Status> {
        if self.no_functions {
            return Err(E_MISSING);
        }
        self.calls
            .borrow_mut()
            .push(Call::ObjectOf(code.0, track.0));
        Ok(if self.no_object {
            0
        } else {
            0x1000 + track.0 as usize
        })
    }
    fn value(&self, object: usize, code: RowCode) -> i32 {
        self.calls.borrow_mut().push(Call::Value(object, code.0));
        let key = (code.0, (object - 0x1000) as u32);
        self.values.borrow().get(&key).copied().unwrap_or(0)
    }
    fn set_value(&self, object: usize, code: RowCode, raw: i32, track: Track, switches: [u32; 3]) {
        self.calls
            .borrow_mut()
            .push(Call::Set(object, code.0, raw, track.0, switches));
        self.values.borrow_mut().insert((code.0, track.0), raw);
    }
}
