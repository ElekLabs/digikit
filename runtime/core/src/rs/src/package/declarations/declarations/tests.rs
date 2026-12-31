//! The owner: what it holds for a record, until when, and what a call gets. What a table may hold is `module_tables::ModuleDeclaration`'s own tests.

use super::*;
use dkheader::{name_hash, tag, PackageHeader, H_REG_OFF, H_REG_SIZE};
use dkrt_abi::declared::{text, DeclaredEffect, DeclaredMachine, DeclaredParameter, NONE};
use dkrt_abi::image::{head, sections};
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

/// Module files of the release before `offered` and `retired`, as `workspace:oldest-core-image` packed them at f571a1c591
/// (`dist/bytes/oldest-core/dt2.card.*.dkm`): their parameter entries have 72 bytes. A card keeps such a file of another author over an update.
const RELEASED: [(&str, &[u8]); 2] = [
    (
        "dyn-fx-gain",
        include_bytes!("release-f571a1c591/dyn-fx-gain.dkm"),
    ),
    ("sine", include_bytes!("release-f571a1c591/sine.dkm")),
];

/// The first parameter of the staged `file`, read as the loader reads it, after the check that a reload makes.
fn first_parameter(name: &str, file: &[u8]) -> DeclaredParameter {
    let word = |at: u32| {
        let at = at as usize;
        u32::from_be_bytes(file[at..at + 4].try_into().unwrap()) as usize
    };
    let table = &file[word(H_REG_OFF)..word(H_REG_OFF) + word(H_REG_SIZE)];
    let exports = PackageHeader::parse(table)
        .unwrap()
        .items(tag::EXPORTS)
        .map_or(&[][..], |(_, items)| items);
    // SAFETY: `head` and `sections` accept the file before anything reads its image.
    unsafe {
        let head = head(file.as_ptr(), file.len() as u32, 4 << 20).unwrap();
        sections(file.as_ptr(), &head).unwrap();
        let judged = Declarations::would_admit(&FakeCore::new(), 0, file.as_ptr(), &head, exports);
        assert_eq!(judged, Ok(()), "{name}");
        let image = NonNull::new_unchecked(file.as_ptr().add(head.image_off as usize) as *mut u8);
        let memory = LoadedModule::staged(
            image,
            head.image_size,
            head.image_size + head.bss,
            Unplaced::new(BaseRelocations::of(file.as_ptr(), &head)),
        );
        let declaration = ModuleDeclaration::read(memory, exports).unwrap().unwrap();
        let mut parameter = DeclaredParameter::EMPTY;
        declaration
            .entry(0, Wanted::Parameter(&mut parameter))
            .unwrap();
        parameter
    }
}

#[test]
fn a_module_file_of_the_release_before_is_taken_and_its_knob_has_no_options() {
    let [(fx, gain), (machine, sine)] = RELEASED;
    let gain = first_parameter(fx, gain);
    assert_eq!(
        gain.dsp,
        [0.0f32, 1.27, 0.5].map(f32::to_bits),
        "an effect knob keeps its range and default"
    );
    let level = first_parameter(machine, sine);
    assert_eq!((level.min, level.max, level.def), (0, 127 << 8, 127 << 8));
    // offered and retired 0, depends on no list
    assert_eq!(level.dsp, [0, 0, NONE]);
}
