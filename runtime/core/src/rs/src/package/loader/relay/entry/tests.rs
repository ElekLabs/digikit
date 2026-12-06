//! The pool entry on the fake platform: its exact bytes, the tail built from the recipe and the live site, the rows, and the descriptor offsets of `relay.s`.
use super::*;
use crate::fake_platform::{FakePlatform, PlatformCall};
use dkheader::{TailRecipe, TailStep};
use dkrt_abi::{profiles, site_frame};
use dkrt_sdk::E_FORMAT;
use std::vec::Vec;

const ENTRY: u32 = 0x2000_0000;
const SHARED: u32 = 0x3000_0000;
const SITE: u32 = 0x1000_0000;
const LEN: u32 = 8;
const STOCK: [u8; 8] = [0x70, 0x06, 0xb2, 0x80, 0x67, 0x00, 0x00, 0x20];

/// The tail of a site of 8 bytes: a copy of the stock bytes and `jmp.l` back (14 bytes), a `Consumed` action resuming at `resume`.
fn tail(resume: u16) -> TailBuild {
    TailBuild::new(TailRecipe::new(&[TailStep::Copy { offset: 0, len: 8 }], resume).unwrap())
}

/// What the entry holds as its tail: the stock bytes and `jmp.l` back behind the site.
fn port_tail() -> Vec<u8> {
    let mut t = STOCK.to_vec();
    t.extend([0x4e, 0xf9]);
    t.extend((SITE + LEN).to_be_bytes());
    t
}

fn fake() -> FakePlatform {
    let f = FakePlatform::new(profiles::DN2);
    f.put_code(SITE, &STOCK);
    f
}

fn code(f: &FakePlatform, addr: u32, n: usize) -> Vec<u8> {
    let mut out = std::vec![0u8; n];
    unsafe { f.read_code(addr, &mut out) };
    out
}

fn word(f: &FakePlatform, addr: u32) -> u32 {
    u32::from_be_bytes(code(f, addr, 4).try_into().unwrap())
}

#[test]
fn write_puts_the_thunk_the_descriptor_and_the_tail_in_the_entry_and_flushes_it() {
    let f = fake();
    unsafe {
        RelayEntry::at(ENTRY)
            .write(&f, SHARED, tail(8), SITE, LEN)
            .unwrap()
    };
    let desc = ENTRY + RelayEntry::DESC;
    let mut thunk = std::vec![0x4f, 0xef, 0xff, 0xfc, 0x48, 0xd7, 0x01, 0x00, 0x41, 0xf9];
    thunk.extend(desc.to_be_bytes());
    thunk.extend([0x4e, 0xf9]);
    thunk.extend(SHARED.to_be_bytes());
    thunk.extend([0x4e, 0x71].repeat(6));
    assert_eq!(code(&f, ENTRY, 32), thunk);
    assert_eq!(
        (
            word(&f, desc),
            word(&f, desc + 4),
            word(&f, desc + 8),
            word(&f, desc + 12)
        ),
        (0, 0, ENTRY + RelayEntry::TAIL, ENTRY + RelayEntry::TAIL + 8),
        "row, arg, tail and resume (both inside the entry)"
    );
    assert_eq!(
        code(&f, ENTRY + RelayEntry::TAIL, 14),
        port_tail(),
        "the tail is built into the entry from the live site"
    );
    assert!(
        code(&f, ENTRY + 62, 66).iter().all(|b| *b == 0),
        "the rest is padding"
    );
    assert_eq!(
        *f.calls.borrow(),
        [
            PlatformCall::Write {
                addr: ENTRY,
                len: 128
            },
            PlatformCall::Flush {
                addr: ENTRY,
                len: 128
            },
        ]
    );
}

#[test]
fn a_tail_the_entry_cannot_hold_or_a_recipe_that_reads_past_the_site_is_refused_and_nothing_is_written(
) {
    let f = fake();
    let entry = RelayEntry::at(ENTRY);
    // the longest site (64 bytes), a call and the jump back are 76 of the 80 bytes an entry holds (`dkheader::TAIL_MAX`)
    let steps = [TailStep::Copy { offset: 0, len: 64 }, TailStep::JsrAbs(1)];
    let fits = TailBuild::new(TailRecipe::new(&steps, 0).unwrap());
    assert_eq!(unsafe { entry.write(&f, SHARED, fits, SITE, 64) }, Ok(()));
    f.calls.borrow_mut().clear();
    // a copy of 8 bytes of a site of 4 reads past it
    assert_eq!(
        unsafe { entry.write(&f, SHARED, tail(0), SITE, 4) },
        Err(E_FORMAT)
    );
    assert!(f.calls.borrow().is_empty());
}

#[test]
fn the_row_is_filled_and_cleared_by_a_word_write_with_a_line_flush_and_the_thunk_is_the_entry() {
    let f = fake();
    let entry = RelayEntry::at(ENTRY);
    unsafe { entry.write(&f, SHARED, tail(0), SITE, LEN).unwrap() };
    f.calls.borrow_mut().clear();
    let desc = ENTRY + RelayEntry::DESC;
    unsafe { entry.fill_row(&f, 0x4100_0040) };
    assert_eq!(word(&f, desc), 0x4100_0040);
    unsafe { entry.clear_row(&f) };
    assert_eq!(word(&f, desc), 0);
    assert_eq!(
        *f.calls.borrow(),
        [
            PlatformCall::Word {
                addr: desc,
                value: 0x4100_0040
            },
            PlatformCall::Flush {
                addr: desc & !15,
                len: 16
            },
            PlatformCall::Word {
                addr: desc,
                value: 0
            },
            PlatformCall::Flush {
                addr: desc & !15,
                len: 16
            },
        ]
    );
    assert_eq!(entry.thunk(), ENTRY);
}

/// The offsets that `relay.s` uses are its `.equ`: the descriptor words are the layout of the entry, the frame offsets those of `dkrt_abi::site_frame` (the one the hooks read).
#[test]
fn the_offsets_of_relay_s_are_those_of_the_entry_and_the_site_frame() {
    let source = include_str!("../../../../../../cf/relay.s");
    let equ = |name: &str| -> u32 {
        source
            .lines()
            .find_map(|line| {
                let (n, v) = line.trim_start().strip_prefix(".equ")?.split_once(',')?;
                (n.trim() == name).then(|| v.split("/*").next().unwrap().trim().parse().unwrap())
            })
            .unwrap_or_else(|| panic!("relay.s has no .equ {name}"))
    };
    assert_eq!(equ("DESC_ROW"), RelayEntry::DESC_ROW);
    assert_eq!(equ("DESC_ARG"), RelayEntry::DESC_ARG);
    assert_eq!(equ("DESC_TAIL"), RelayEntry::DESC_TAIL);
    assert_eq!(equ("DESC_RESUME"), RelayEntry::DESC_RESUME);
    assert_eq!(equ("ACTION_RETURN"), site_frame::RETURN);
    assert_eq!(equ("ACTION_CONSUMED"), site_frame::CONSUMED);
    assert_eq!(equ("FRAME_D") as usize, site_frame::FRAME_D);
    assert_eq!(equ("FRAME_A0") as usize, site_frame::FRAME_A0);
    assert_eq!(equ("FRAME_CCR") as usize, site_frame::FRAME_CCR);
    assert_eq!(equ("FRAME_BYTES") as usize, site_frame::FRAME_BYTES);
    assert_eq!(equ("SITE_STACK") as usize, site_frame::SITE_STACK);
}
