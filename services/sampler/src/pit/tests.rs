use super::*;
use crate::fake::FakeRegs;

const TABLE: u32 = 0x4000_0000;
const HANDLER: u32 = 0x4700_0100;
const STOCK: u32 = 0x4000_1252;
const SLOT_AT: u32 = TABLE + VECTOR * 4;

fn chip() -> FakeRegs {
    let regs = FakeRegs::default();
    regs.set(SLOT_AT, STOCK);
    regs.set(IMRL, 1 << SOURCE);
    regs
}

#[test]
fn a_claim_sets_the_vector_the_level_and_the_timer_and_opens_the_source_last() {
    let regs = chip();
    Pit1::claim(&regs, TABLE, HANDLER, 1234).unwrap();
    assert_eq!(
        regs.writes(),
        [
            (SLOT_AT, HANDLER),
            (ICR, 6),
            (PMR, 1234),
            (PCSR, u32::from(RUN)),
            (CIMR, 14)
        ]
    );
}

#[test]
fn a_release_stops_clears_masks_and_only_then_restores_the_vector() {
    let regs = chip();
    let pit = Pit1::claim(&regs, TABLE, HANDLER, 1234).unwrap();
    regs.forget();
    pit.release(&regs);
    assert_eq!(
        regs.writes(),
        [
            (PCSR, 0),
            (PCSR, 4),
            (SIMR, 14),
            (ICR, 0),
            (SLOT_AT, STOCK),
            (PMR, 0),
            (PCSR, 0)
        ]
    );
}

#[test]
fn a_stopped_clock_is_started_and_stopped_again() {
    let regs = chip();
    regs.set(PPMHR0, SLOT_BIT);
    let pit = Pit1::claim(&regs, TABLE, HANDLER, 1).unwrap();
    assert_eq!(regs.writes()[0], (PPMCR0, 33));
    pit.release(&regs);
    assert_eq!(regs.writes().last(), Some(&(PPMSR0, 33)));
}

#[test]
fn a_running_timer_is_not_taken_and_nothing_stays_changed() {
    let regs = chip();
    regs.set(PCSR, u32::from(EN));
    regs.set(PPMHR0, SLOT_BIT);
    assert_eq!(Pit1::claim(&regs, TABLE, HANDLER, 1), None);
    assert_eq!(regs.writes(), [(PPMCR0, 33), (PPMSR0, 33)]);
}

#[test]
fn a_timer_that_somebody_else_reprogrammed_is_left_to_them() {
    let regs = chip();
    let pit = Pit1::claim(&regs, TABLE, HANDLER, 1).unwrap();
    assert!(pit.held(&regs, false));
    regs.set(PCSR, 0x33);
    assert!(!pit.held(&regs, false));
    regs.forget();
    pit.release(&regs);
    assert_eq!(regs.writes(), [(SIMR, 14), (ICR, 0), (SLOT_AT, STOCK)]);
}
