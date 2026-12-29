use super::*;

fn bank() -> Box<Bank> {
    // SAFETY: a bank is atomics only, and zero is a value of each
    unsafe { Box::new(core::mem::zeroed()) }
}

/// An address that starts its probe at slot `slot`; `n` selects one of many.
fn colliding(slot: u32, n: u32) -> u32 {
    let mut found = (0x4000_0000u32..)
        .step_by(2)
        .filter(|a| ((a ^ (a >> 11)) >> 1) as usize % SLOTS == slot as usize);
    found.nth(n as usize).unwrap()
}

fn rows(bank: &Bank) -> Vec<(u32, u32)> {
    let mut rows: Vec<_> = (0..bank.compact()).map(|i| bank.row(i)).collect();
    rows.sort_unstable();
    rows
}

#[test]
fn samples_of_one_address_add_up_and_the_kinds_are_counted_apart() {
    let bank = bank();
    for (sample, in_handler) in [
        (Sample::Code(0x4000_1000), false),
        (Sample::Code(0x4000_1000), true),
        (Sample::Code(0x4000_2000), false),
        (Sample::Idle, false),
        (Sample::Outside, true),
    ] {
        bank.record(sample, in_handler);
    }
    assert_eq!(
        bank.counts(),
        Counts {
            taken: 5,
            idle: 1,
            handler: 2,
            outside: 1,
            dropped: 0
        }
    );
    assert_eq!(rows(&bank), [(0x4000_1000, 2), (0x4000_2000, 1)]);
}

#[test]
fn a_sample_that_finds_no_slot_within_the_probes_is_counted_as_dropped() {
    let bank = bank();
    for n in 0..PROBES as u32 + 1 {
        bank.record(Sample::Code(colliding(7, n)), false);
    }
    assert_eq!(bank.counts().dropped, 1);
    assert_eq!(rows(&bank).len(), PROBES);
}

#[test]
fn probing_wraps_at_the_end_of_the_table() {
    let bank = bank();
    for n in 0..3 {
        bank.record(Sample::Code(colliding(SLOTS as u32 - 1, n)), false);
    }
    assert_eq!(rows(&bank).len(), 3);
    assert_eq!(bank.counts().dropped, 0);
}

#[test]
fn a_cleared_bank_is_empty() {
    let bank = bank();
    bank.record(Sample::Code(0x4000_1000), true);
    bank.clear();
    assert_eq!(bank.counts(), Counts::default());
    assert_eq!(rows(&bank), []);
}
