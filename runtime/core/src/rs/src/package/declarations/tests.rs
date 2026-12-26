//! The owner: what it holds for a record, until when, and what a call gets. What a table may hold is `module_tables::ModuleDeclaration`'s own tests.

use super::*;
use crate::test_lock::LOCK;
use dkheader::name_hash;
use dkrt_abi::declared::{text, DeclaredEffect, DeclaredMachine};
use dkrt_sdk::declaration as layout;
use dkrt_test_support::{FakeCore, ServiceCall};
use module_tables::Reason;

const BASE: u32 = 0x0100_0000;
const SIZE: usize = 0x100;
const COUNT: usize = 0x40;
const TEXT: usize = 0x80;

/// A module with one machine whose id, label and short label are `name`, and the `EXPORTS` items of its header table.
struct Image {
    bytes: Box<[u8; SIZE]>,
    exports: Vec<u8>,
}

impl Image {
    fn new(name: &str) -> Image {
        let mut bytes = Box::new([0u8; SIZE]);
        let mut word = |at: usize, w: u32| bytes[at..at + 4].copy_from_slice(&w.to_be_bytes());
        word(4, layout::MACHINE_DEF_BYTES);
        for field in [
            layout::IDENTITY_DEF_ID,
            layout::IDENTITY_DEF_LABEL,
            layout::IDENTITY_DEF_SHORT_LABEL,
        ] {
            word(4 + field as usize, BASE + TEXT as u32);
        }
        word(COUNT, 1);
        bytes[TEXT..TEXT + name.len()].copy_from_slice(name.as_bytes());
        let mut exports = Vec::new();
        for (export, at) in [
            ("dk_module_machines", 4),
            ("dk_module_machines_count", COUNT as u32),
        ] {
            exports.extend(name_hash(export).to_be_bytes());
            exports.extend(at.to_be_bytes());
        }
        Image { bytes, exports }
    }

    fn admit(&mut self, core: &FakeCore, rec: usize) -> Result<(), i32> {
        let image = NonNull::new(self.bytes.as_mut_ptr()).unwrap();
        // SAFETY: the box outlives the test's last read, which `reset` or `withdraw` ends.
        unsafe { admit(core, rec, image, BASE, SIZE as u32, &self.exports) }
    }
}

fn label(owner: u8) -> Result<Vec<u8>, i32> {
    let mut out = DeclaredMachine::EMPTY;
    match entry(owner, 0, Wanted::Machine(&mut out)) {
        OK => Ok(text(&out.label).to_vec()),
        status => Err(status),
    }
}

#[test]
fn the_entries_of_a_record_are_given_until_its_module_goes_and_anew_after_a_reload() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    reset();
    let core = FakeCore::new();
    let (mut first, mut second) = (Image::new("one"), Image::new("two"));
    assert_eq!(label(2), Err(E_NOT_FOUND));
    assert_eq!(first.admit(&core, 1), Ok(()));
    assert_eq!(counts(1).machines, 1);
    assert_eq!(counts(0), DeclaredCounts::default());
    assert_eq!(label(2), Ok(b"one".to_vec()));
    // another record, no record, an entry past the count, another table
    assert_eq!(label(1), Err(E_NOT_FOUND));
    assert_eq!(label(0), Err(E_NOT_FOUND));
    let mut out = DeclaredMachine::EMPTY;
    assert_eq!(entry(2, 1, Wanted::Machine(&mut out)), E_NOT_FOUND);
    let mut effect = DeclaredEffect::EMPTY;
    assert_eq!(entry(2, 0, Wanted::Effect(&mut effect)), E_NOT_FOUND);
    withdraw(1);
    assert_eq!(label(2), Err(E_NOT_FOUND));
    assert_eq!(counts(1), DeclaredCounts::default());
    assert_eq!(second.admit(&core, 1), Ok(()));
    assert_eq!(label(2), Ok(b"two".to_vec()));
    reset();
}

#[test]
fn a_refused_module_holds_nothing_and_is_logged_once() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    reset();
    let core = FakeCore::new();
    let mut image = Image::new("one");
    image.bytes[COUNT..COUNT + 4].copy_from_slice(&1000u32.to_be_bytes());
    assert_eq!(image.admit(&core, 0), Err(E_FORMAT));
    assert_eq!(counts(0), DeclaredCounts::default());
    let logs: Vec<_> = core
        .calls
        .borrow()
        .iter()
        .filter_map(|call| match call {
            ServiceCall::Log { kind, args, .. } => Some((*kind, *args)),
            _ => None,
        })
        .collect();
    let over = Reason::OverLimit as u32;
    assert_eq!(
        logs,
        [(
            dkrt_sdk::logk::DECLARATION_REFUSED,
            [1, 1, u32::MAX, over, 0]
        )]
    );
    reset();
}

#[test]
fn a_call_from_another_task_than_the_ui_task_is_refused() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    reset();
    crate::resident_query::reset();
    let mut out = DeclaredMachine::EMPTY;
    // SAFETY: the fake kernel's current task, under the lock.
    let answers = unsafe {
        crate::io::TEST_CURRENT = 1;
        crate::resident_query::note_ui_task();
        let ui = entry(1, 0, Wanted::Machine(&mut out));
        crate::io::TEST_CURRENT = 2;
        let other = entry(1, 0, Wanted::Machine(&mut out));
        crate::io::TEST_CURRENT = 0;
        (ui, other)
    };
    crate::resident_query::reset();
    assert_eq!(answers, (E_NOT_FOUND, E_CONTEXT));
}
