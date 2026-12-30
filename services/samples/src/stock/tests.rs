use super::*;
use dkrt_test_support::FakeCore;

const REC: u32 = 0x1000;
const CTL: u32 = 0x2000;

fn bound() -> (StockTracks, Writes) {
    let mut w = Writes::new();
    w.reserve(STOCK, REC, CTL);
    w.ready(STOCK);
    let mut s = StockTracks::new();
    s.bound = 1;
    (s, w)
}

fn handle(token: u32) -> Handle {
    Handle {
        id: 0x81,
        token,
        base_l: 0x1100_0000,
        base_r: 0x1100_4000,
        frames: 1000,
        rate: 48000,
        channels: 2,
    }
}

/// `n` passes of one track: the track's step, then the writer's pass and the link's pass.
fn run(s: &mut StockTracks, w: &mut Writes, fake: &FakeCore, k: usize, key: Key, h: &Handle, n: usize) {
    for _ in 0..n {
        s.step_track(k, key, h, w);
        // SAFETY: the fake's link calls
        unsafe {
            w.pump(fake);
            fake.link.borrow_mut().pump();
        }
    }
}

/// The (destination, first word) of each write that reached the fake link, in order.
fn wire(fake: &FakeCore) -> std::vec::Vec<(u32, u32)> {
    fake.link
        .borrow()
        .t
        .wire
        .iter()
        .map(|x| (x.dst, u32::from_le_bytes([x.bytes[0], x.bytes[1], x.bytes[2], x.bytes[3]])))
        .collect()
}

#[test]
fn a_track_that_selects_a_slot_publishes_it_ready_last() {
    let (mut s, mut w) = bound();
    let fake = FakeCore::new();
    let key = Key { slot: 0x81, token: 7 };
    run(&mut s, &mut w, &fake, 3, key, &handle(7), 60);
    // record words 1.. (token first), control CLOSED = 0, then ready = 1
    assert_eq!(wire(&fake), [(REC + 3 * 32 + 4, 7), (CTL + 3 * 16, 0), (REC + 3 * 32, 1)]);
    assert!(s.tracks[3].shown == key && s.tracks[3].state == IDLE);
}

#[test]
fn another_slot_closes_and_drains_before_the_new_record() {
    let (mut s, mut w) = bound();
    let fake = FakeCore::new();
    run(&mut s, &mut w, &fake, 0, Key { slot: 0x81, token: 7 }, &handle(7), 60);
    let before = wire(&fake).len();
    let next = Key { slot: 0x82, token: 9 };
    run(&mut s, &mut w, &fake, 0, next, &handle(9), 60);
    // CLOSED = 1, ready = 0, then the publish of the new token
    assert_eq!(
        wire(&fake)[before..],
        [(CTL, 1), (REC, 0), (REC + 4, 9), (CTL, 0), (REC, 1)]
    );
    assert!(s.tracks[0].shown == next);
}

#[test]
fn an_empty_or_lost_slot_only_closes() {
    let (mut s, mut w) = bound();
    let fake = FakeCore::new();
    run(&mut s, &mut w, &fake, 5, Key { slot: 0x81, token: 7 }, &handle(7), 60);
    let before = wire(&fake).len();
    run(&mut s, &mut w, &fake, 5, NONE, &HANDLE0, 60);
    assert_eq!(wire(&fake)[before..], [(CTL + 5 * 16, 1), (REC + 5 * 32, 0)]);
    assert!(s.tracks[5].shown == NONE && s.tracks[5].state == IDLE);
}

#[test]
fn an_unchanged_track_writes_nothing() {
    let (mut s, mut w) = bound();
    let fake = FakeCore::new();
    run(&mut s, &mut w, &fake, 2, NONE, &HANDLE0, 20);
    assert!(wire(&fake).is_empty());
}

#[test]
fn the_slot_word_keeps_the_slot_id_bits() {
    assert_eq!(slot_of(0x81), 0x81);
    assert_eq!(slot_of(0xfc81), 0x081);
}
