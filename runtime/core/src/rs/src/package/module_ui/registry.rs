//! The registry of the device's module enrollments: the one static, the interrupt lock around it, and the entry points the package calls.

use super::call::{CallSlot, REPLY_MAX};
use super::descriptor::{Descriptor, DESCRIPTOR_MAX};
use super::enrollment::Enrollment;
use super::query_table::QueryTable;
use super::request::{take_word, CALL, POLL};
use crate::package::resident::{platform, transport};
use crate::package::{entry, files, module_cmds, records};
use core::ptr::addr_of_mut;
use dkrt_abi::{mem::cstr_len, REC_CEIL};

use dkrt_sdk::proto::{E_MSG, E_STATE};
use dkrt_sdk::{E_CONTEXT, E_FORMAT, E_NOT_FOUND, OK};

/// Allocate nonzero generation and revision tokens. The selection sequence varies across normal boots.
pub(super) struct Registry {
    pub(super) serial: u32,
    pub(super) next_rec: usize,
    /// The one query call of the device (`call.rs`).
    pub(super) call: CallSlot,
    /// The next UI pass serves a call before a settings request (and the other way round), so neither starves.
    pub(super) call_first: bool,
    /// UI passes, the clock of an unread outcome when the DSP block counter is absent.
    pub(super) passes: u32,
}

impl Registry {
    pub(super) const EMPTY: Self = Self {
        serial: 0,
        next_rec: 0,
        call: CallSlot::IDLE,
        call_first: false,
        passes: 0,
    };

    pub(super) fn next(&mut self) -> u32 {
        self.serial = self.serial.wrapping_add(1).max(1);
        self.serial
    }

    pub(super) fn publish(&mut self, rec: usize) {
        let Some(slot) = enrollment(rec) else {
            return;
        };
        if !slot.descriptor.is_registered() {
            return;
        }
        let instance = self.next();
        slot.instance = instance;
        slot.scope_revision = instance;
    }

    /// The module unloads: its enrollment, queued call and held outcome go before its code is released.
    pub(super) fn withdraw(&mut self, rec: usize) {
        if let Some(slot) = enrollment(rec) {
            *slot = Enrollment::EMPTY;
        }
        self.cancel_calls(rec);
    }

    pub(super) fn changed(&mut self, rec: usize, key: &[u8]) {
        let Some(slot) = enrollment(rec) else {
            return;
        };
        if let Some(index) = slot.descriptor.key_index(key) {
            slot.field_revisions[index] = self.next();
        }
    }

    pub(super) fn scope_changed(&mut self) {
        let rev = self.next();
        unsafe {
            records::index().each(|record| enrollment_of(record).map_or((), |e| e.rescope(rev)))
        };
    }

    pub(super) fn handle(&mut self, body: &[u8], out: &mut [u8]) -> Result<usize, i32> {
        let (&verb, rest) = body.split_first().ok_or(E_MSG)?;
        let (&rec, mut rest) = rest.split_first().ok_or(E_MSG)?;
        let instance = take_word(&mut rest)?;
        let rec = rec as usize;
        let slot = enrollment(rec)
            .filter(|slot| slot.matches(instance))
            .ok_or(E_NOT_FOUND)?;
        let draining = unsafe { module_cmds::is_draining(rec) };
        if verb == CALL {
            return self.queue_call(rec, rest, draining);
        }
        let result = slot.handle(verb, rest, out, draining);
        if verb == POLL && result == Err(E_NOT_FOUND) {
            let mut tail = rest;
            let ticket = take_word(&mut tail)?;
            return self.poll_call(rec, instance, ticket, out);
        }
        result
    }

    /// Keep the module's own query table (no copy). Registered once, after the module's descriptor: the instance exists only for a
    /// module that registered one.
    pub(super) fn set_queries(&mut self, rec: usize, table: *const u8, count: u32) -> i32 {
        let Some(slot) = enrollment(rec) else {
            return E_STATE;
        };
        if !slot.descriptor.is_registered() || !slot.queries.is_empty() {
            return E_STATE;
        }
        match unsafe { QueryTable::parse(table, count) } {
            Some(parsed) => {
                slot.queries = parsed;
                OK
            }
            None => E_FORMAT,
        }
    }
}

pub(super) static mut REGISTRY: Registry = Registry::EMPTY;

/// The enrollment in the settings part of module `rec`'s record: `None` when the module has no record or its file imports no register call, so its block has no part. Reached under
/// `locked` (the MIDI task) or on the UI task, and withdrawn with the record before the block is freed.
pub(super) fn enrollment(rec: usize) -> Option<&'static mut Enrollment> {
    unsafe { records::index().get(rec).and_then(enrollment_of) }
}

fn enrollment_of(record: &'static mut records::ModuleRecord) -> Option<&'static mut Enrollment> {
    unsafe { (record.ui_part() as *mut Enrollment).as_mut() }
}

pub(super) unsafe fn locked<T>(f: impl FnOnce(&mut Registry) -> T) -> T {
    let mask = platform::irq_mask();
    let result = f(&mut *addr_of_mut!(REGISTRY));
    platform::irq_restore(mask);
    result
}

/// Called before the boot's first content module loads.
pub(crate) unsafe fn set_boot_sequence(seq: u32) {
    locked(|registry| registry.serial = seq.wrapping_mul(0x9e37_79b9));
}

pub(crate) unsafe extern "C" fn dk_workbench_register(
    ctx: *mut u8,
    descriptor: *const u8,
    size: u32,
) -> i32 {
    let Some(rec) = entry::own_rec(ctx).filter(|&rec| rec < REC_CEIL) else {
        return E_CONTEXT;
    };
    if !files::in_init(rec) {
        return E_CONTEXT;
    }
    if descriptor.is_null() || size as usize > DESCRIPTOR_MAX {
        return E_FORMAT;
    }
    let module = records::module(rec);
    let name =
        core::slice::from_raw_parts(module.name.as_ptr(), cstr_len(module.name.as_ptr(), 31));
    let Some(descriptor) =
        Descriptor::parse(name, core::slice::from_raw_parts(descriptor, size as usize))
    else {
        return E_FORMAT;
    };
    locked(|_| {
        let Some(slot) = enrollment(rec) else {
            return E_CONTEXT;
        };
        if slot.descriptor.is_registered() {
            return E_STATE;
        }
        slot.descriptor = descriptor;
        OK
    })
}

pub(crate) unsafe extern "C" fn dk_workbench_register_queries(
    ctx: *mut u8,
    table: *const u8,
    count: u32,
) -> i32 {
    let Some(rec) = entry::own_rec(ctx).filter(|&rec| rec < REC_CEIL) else {
        return E_CONTEXT;
    };
    if !files::in_init(rec) {
        return E_CONTEXT;
    }
    locked(|registry| registry.set_queries(rec, table, count))
}

/// A query table for host tests that stands in for the one a module hands over: one entry per method number, each answering one byte 0xAB.
#[cfg(test)]
pub(crate) fn stand_in_queries(methods: &[u8]) -> *const u8 {
    unsafe extern "C" fn answer(
        _: *mut u8,
        _: *const u8,
        _: u32,
        out: *mut u8,
        out_len: *mut u32,
    ) -> i32 {
        *out = 0xAB;
        *out_len = 1;
        0
    }
    let table: Vec<super::query_table::Query> = methods
        .iter()
        .map(|&m| super::query_table::Query::new(m, answer))
        .collect();
    Vec::leak(table).as_ptr() as *const u8
}

pub(crate) unsafe fn publish(rec: usize) {
    locked(|registry| registry.publish(rec))
}

pub(crate) unsafe fn withdraw(rec: usize) {
    if rec < REC_CEIL {
        locked(|registry| registry.withdraw(rec));
    }
}

pub(crate) unsafe fn instance(rec: usize) -> u32 {
    locked(|_| enrollment(rec).map_or(0, |slot| slot.instance))
}

/// The number of queries the record registered (tests: what Workbench discovery depends on).
#[cfg(test)]
pub(crate) unsafe fn query_count(rec: usize) -> usize {
    locked(|_| enrollment(rec).map_or(0, |slot| slot.queries.len()))
}

pub(crate) unsafe fn setting_changed(rec: usize, key: &[u8]) {
    locked(|registry| registry.changed(rec, key))
}

pub(crate) unsafe fn scope_changed() {
    locked(Registry::scope_changed)
}

pub(crate) unsafe fn command(seq: u32, _buf: *mut u8, body: *const u8, len: usize) -> i32 {
    use dkrt_sdk::proto::CMD_MODULE_UI;
    let out = core::slice::from_raw_parts_mut(transport::rbody().add(1), REPLY_MAX + 5);
    match locked(|registry| registry.handle(core::slice::from_raw_parts(body, len), out)) {
        Ok(size) => transport::reply(CMD_MODULE_UI, seq, OK, size),
        Err(status) => transport::reply(CMD_MODULE_UI, seq, status, 0),
    }
}

/// Test only: every module record enrolled in a host block with a settings part, as a load of a module that registers settings leaves them.
#[cfg(test)]
pub(super) fn enroll_blocks() {
    for rec in 0..REC_CEIL {
        unsafe { records::enroll_host_block(rec, 16, Some(super::enrollment::PART)) };
    }
}

/// Test only: the enrollment of module `rec`.
#[cfg(test)]
pub(super) fn ui(rec: usize) -> &'static mut Enrollment {
    enrollment(rec).expect("the test enrolled its blocks")
}
