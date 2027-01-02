use super::*;

/// 132 MIPS: 128 us on the wire.
const INTERVAL: u64 = 16_896;
const ROOM: usize = 1023;

fn input() -> PanelInput {
    PanelInput::new(132_000_000)
}

#[test]
fn a_packet_is_due_when_it_is_queued() {
    let mut input = input();
    assert_eq!(input.due_in(500), None, "nothing queued");
    input.push(0x20, 1, 500).unwrap();
    assert_eq!(input.due_in(500), Some(0));
    assert_eq!(input.due_in(900), Some(0), "late: due, never negative");
    assert!(input.wants_step(500));
}

#[test]
fn a_guest_that_cannot_take_it_gets_the_next_try_a_packet_time_later() {
    let mut input = input();
    input.push(0x20, 1, 500).unwrap();
    input.retry(500);
    assert_eq!(input.due_in(500), Some(INTERVAL));
    assert!(!input.wants_step(500 + INTERVAL - 1));
    assert!(input.wants_step(500 + INTERVAL));
    input.push(0x20, 0, 600).unwrap();
    assert_eq!(
        input.due_in(600),
        Some(INTERVAL - 100),
        "a later packet waits with the first"
    );
}

#[test]
fn a_full_ring_takes_whole_packets_and_the_rest_waits() {
    let mut input = input();
    for value in 1..=3 {
        input.push(0x30, value, 0).unwrap();
    }
    assert_eq!(input.take(1, 100), [0u8; 0], "no room for a packet");
    assert!(!input.irq_pending());
    assert_eq!(input.due_in(100), Some(INTERVAL));
    assert_eq!(input.take(3, 200), [0x30, 1]);
    assert_eq!(input.due_in(200), None, "the interrupt goes first");
    input.irq_taken();
    assert_eq!(input.due_in(200), Some(INTERVAL));
    assert_eq!(input.take(ROOM, 200 + INTERVAL), [0x30, 2, 0x30, 3]);
    input.irq_taken();
    assert_eq!(input.pending(), 0);
}

#[test]
fn packets_in_a_row_go_in_order() {
    let mut input = input();
    input.push(0x20, 1, 0).unwrap();
    input.push(0x20, 0, 0).unwrap();
    assert_eq!(input.take(ROOM, 0), [0x20, 1, 0x20, 0]);
    input.push(0x20, 2, 40).unwrap();
    assert!(input.wants_step(40), "the interrupt is still to offer");
    assert_eq!(input.due_in(40), None);
    input.irq_taken();
    assert_eq!(
        input.due_in(41),
        Some(INTERVAL - 41),
        "a packet time after the last write"
    );
}

#[test]
fn a_masked_interrupt_lets_batches_run_down_to_its_level() {
    assert_eq!(batch_level(3, 7), Some(3), "raised above: ends below 3");
    assert_eq!(batch_level(3, 3), Some(3), "the same level masks it");
    assert_eq!(batch_level(3, 2), None, "unmasked: offer it");
    assert_eq!(batch_level(0, 0), Some(0), "masked at the controller");
}

#[test]
fn a_snapshot_keeps_the_waiting_packet_and_its_due_tick() {
    let mut saved = input();
    saved.push(0x20, 1, 500).unwrap();
    saved.retry(500);
    let mut w = periph::snap::Writer::new();
    saved.snap_save(&mut w);
    let mut loaded = input();
    assert!(
        loaded
            .snap_load(&mut periph::snap::Reader::new(&w.buf))
            .unwrap()
    );
    assert_eq!(loaded.due_in(500), Some(INTERVAL));
    assert_eq!(loaded.take(ROOM, 500 + INTERVAL), [0x20, 1]);
}

#[test]
fn an_older_snapshot_has_no_section_and_its_packet_is_due_at_once() {
    let mut w = periph::snap::Writer::new();
    w.bytes(&[0x20, 1]);
    w.bool(false);
    let mut loaded = input();
    let mut r = periph::snap::Reader::new(&w.buf);
    assert!(!loaded.snap_load(&mut r).unwrap());
    loaded.snap_load_legacy(&mut r, 900).unwrap();
    assert_eq!(loaded.due_in(900), Some(0));
    assert!(r.is_empty());
}
