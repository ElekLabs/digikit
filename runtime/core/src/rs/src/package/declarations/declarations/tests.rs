//! The owner: what it holds for a record, until when, and what a call gets. What a table may hold is `module_tables::ModuleDeclaration`'s own tests.

use super::*;
use dkheader::name_hash;
use dkrt_abi::declared::{text, DeclaredEffect, DeclaredMachine, DeclaredParameter, NONE};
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

    /// A knob of the machine, in an entry of `size` bytes; the bytes behind it are set, as whatever follows it in a module.
    fn add_knob(&mut self, size: u32) {
        const KNOB: usize = 0x90;
        const KNOB_COUNT: usize = 0xf0;
        self.bytes[KNOB..KNOB_COUNT].fill(0xff);
        self.bytes[KNOB..KNOB + size as usize].fill(0);
        let name = BASE + TEXT as u32;
        let mut word = |at: usize, w: u32| {
            self.bytes[at..at + 4].copy_from_slice(&w.to_be_bytes());
        };
        word(KNOB, size);
        for (field, value) in [
            (layout::PARAMETER_DEF_ID, name),
            (layout::PARAMETER_DEF_UNIT, name),
            (layout::PARAMETER_DEF_LABEL, name),
            (layout::PARAMETER_DEF_SHORT_LABEL, name),
            (layout::PARAMETER_DEF_MAX, 127 << 8),
            (layout::PARAMETER_DEF_DEF, 64 << 8),
        ] {
            word(KNOB + field as usize, value);
        }
        word(KNOB_COUNT, 1);
        for (export, at) in [
            ("dk_module_parameters", KNOB),
            ("dk_module_parameters_count", KNOB_COUNT),
        ] {
            self.exports.extend(name_hash(export).to_be_bytes());
            self.exports.extend((at as u32).to_be_bytes());
        }
    }

    fn admit(&mut self, held: &mut Declarations, core: &FakeCore, rec: usize) -> Result<(), i32> {
        let image = NonNull::new(self.bytes.as_mut_ptr()).unwrap();
        // SAFETY: the box outlives `held`'s last read.
        unsafe { held.admit(core, rec, image, BASE, SIZE as u32, &self.exports) }
    }
}

fn label(held: &Declarations, owner: u8) -> Result<Vec<u8>, i32> {
    let mut out = DeclaredMachine::EMPTY;
    match held.entry(owner, 0, Wanted::Machine(&mut out)) {
        OK => Ok(text(&out.label).to_vec()),
        status => Err(status),
    }
}

#[test]
fn the_entries_of_a_record_are_given_until_its_module_goes_and_anew_after_a_reload() {
    let mut held = Declarations::new();
    let core = FakeCore::new();
    let (mut first, mut second) = (Image::new("one"), Image::new("two"));
    assert_eq!(label(&held, 2), Err(E_NOT_FOUND));
    assert_eq!(first.admit(&mut held, &core, 1), Ok(()));
    assert_eq!(held.counts(1).machines, 1);
    assert_eq!(held.counts(0), DeclaredCounts::default());
    assert_eq!(label(&held, 2), Ok(b"one".to_vec()));
    // another record, no record, an entry past the count, another table
    assert_eq!(label(&held, 1), Err(E_NOT_FOUND));
    assert_eq!(label(&held, 0), Err(E_NOT_FOUND));
    let mut out = DeclaredMachine::EMPTY;
    assert_eq!(held.entry(2, 1, Wanted::Machine(&mut out)), E_NOT_FOUND);
    let mut effect = DeclaredEffect::EMPTY;
    assert_eq!(held.entry(2, 0, Wanted::Effect(&mut effect)), E_NOT_FOUND);
    held.withdraw(1);
    assert_eq!(label(&held, 2), Err(E_NOT_FOUND));
    assert_eq!(held.counts(1), DeclaredCounts::default());
    assert_eq!(second.admit(&mut held, &core, 1), Ok(()));
    assert_eq!(label(&held, 2), Ok(b"two".to_vec()));
}

#[test]
fn a_refused_module_holds_nothing_and_is_logged_once() {
    let mut held = Declarations::new();
    let core = FakeCore::new();
    let mut image = Image::new("one");
    image.bytes[COUNT..COUNT + 4].copy_from_slice(&1000u32.to_be_bytes());
    assert_eq!(image.admit(&mut held, &core, 0), Err(E_FORMAT));
    assert_eq!(held.counts(0), DeclaredCounts::default());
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
}

#[test]
fn an_entry_of_the_first_size_is_taken_and_the_fields_it_has_not_read_as_unset() {
    let mut held = Declarations::new();
    let core = FakeCore::new();
    let mut image = Image::new("one");
    image.add_knob(layout::PARAMETER_DEF_V1_BYTES);
    assert_eq!(image.admit(&mut held, &core, 0), Ok(()));
    let mut knob = DeclaredParameter::EMPTY;
    assert_eq!(held.entry(1, 0, Wanted::Parameter(&mut knob)), OK);
    assert_eq!((knob.min, knob.max, knob.def), (0, 127 << 8, 64 << 8));
    // offered and retired 0, depends on no list: the bytes behind the entry are not read
    assert_eq!(knob.dsp, [0, 0, NONE]);
}
