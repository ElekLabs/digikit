//! The tail builder on a fake site: the recipe of the sequencer's call site, copies, the jump back and the refusals.
use super::*;

const SEQ: [TailStep; 2] = [TailStep::JsrAbs(0x400d_6982), TailStep::JmpAbs(0x400d_821e)];

fn seq() -> TailBuild {
    TailBuild::new(TailRecipe::new(&SEQ, 6).unwrap())
}

#[test]
fn the_call_site_of_the_sequencer_builds_a_call_and_a_final_jump_with_no_copy_and_no_jump_back() {
    let mut out = [0xaau8; 16];
    // the live site bytes are not read: the recipe has no copy
    let n = seq().build(&[], 0x400d_8206, &mut out).unwrap();
    assert_eq!(n, 12);
    assert_eq!(
        out[..12],
        [0x4e, 0xb9, 0x40, 0x0d, 0x69, 0x82, 0x4e, 0xf9, 0x40, 0x0d, 0x82, 0x1e]
    );
    assert_eq!(out[12..], [0xaa; 4], "nothing behind the tail is touched");
    assert_eq!((seq().resume(), seq().len()), (6, 12));
}

#[test]
fn a_copy_reads_the_live_site_and_the_tail_falls_through_to_the_jump_back() {
    let site = [0x4f, 0xef, 0xff, 0xcc, 0x48, 0xd7, 0x3c, 0x0c];
    let b = TailBuild::new(
        TailRecipe::new(
            &[
                TailStep::Copy { offset: 4, len: 4 },
                TailStep::JsrAbs(0x1000),
                TailStep::Copy { offset: 0, len: 4 },
            ],
            0,
        )
        .unwrap(),
    );
    let mut out = [0u8; 40];
    let n = b.build(&site, 0x2000_0008, &mut out).unwrap();
    let mut want = site[4..].to_vec();
    want.extend([0x4e, 0xb9, 0, 0, 0x10, 0]);
    want.extend(&site[..4]);
    want.extend([0x4e, 0xf9, 0x20, 0, 0, 8]);
    assert_eq!(out[..n], want[..]);
}

#[test]
fn a_plain_tail_is_a_copy_of_the_site_and_a_jump_behind_it() {
    let site = [0x70, 0x06, 0xb2, 0x80, 0x67, 0x00, 0x00, 0x20];
    let mut out = [0u8; 14];
    let n = TailBuild::plain(8)
        .unwrap()
        .build(&site, 0x1000_0008, &mut out)
        .unwrap();
    let mut want = site.to_vec();
    want.extend([0x4e, 0xf9, 0x10, 0, 0, 8]);
    assert_eq!((n, &out[..]), (14, &want[..]));
    assert!(TailBuild::plain(0).is_none());
}

#[test]
fn a_copy_past_the_site_is_a_format_error_and_a_short_room_a_range_error_with_nothing_written() {
    let b = TailBuild::plain(8).unwrap();
    let mut out = [0x55u8; 14];
    assert_eq!(b.build(&[0; 6], 0, &mut out), Err(E_FORMAT));
    assert_eq!(b.build(&[0; 8], 0, &mut out[..13]), Err(E_RANGE));
    assert_eq!(out, [0x55; 14]);
}
