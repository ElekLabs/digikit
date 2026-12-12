use super::*;

const SEQ: [TailStep; 2] = [TailStep::JsrAbs(0x400d_6982), TailStep::JmpAbs(0x400d_821e)];

#[test]
fn the_size_of_a_built_tail_counts_the_steps_and_a_jump_back_unless_the_last_step_is_a_jump() {
    // the sequencer's call site: no copy, no jump back after the final jmp
    let r = TailRecipe::new(&SEQ, 6).unwrap();
    assert_eq!(
        (r.built_len(), r.falls_through(), r.reads()),
        (12, false, 0)
    );
    // a copy and a call fall through: 8 + 6 + 6
    let r = TailRecipe::new(
        &[TailStep::Copy { offset: 0, len: 8 }, TailStep::JsrAbs(1)],
        0,
    )
    .unwrap();
    assert_eq!((r.built_len(), r.falls_through(), r.reads()), (20, true, 8));
}

#[test]
fn a_recipe_the_entry_cannot_hold_or_that_makes_no_sense_is_refused() {
    let copy = |offset, len| TailStep::Copy { offset, len };
    assert!(TailRecipe::new(&[], 0).is_err());
    assert!(TailRecipe::new(&[TailStep::JsrAbs(1); TAIL_STEPS_MAX + 1], 0).is_err());
    assert!(TailRecipe::new(&[copy(0, 0)], 0).is_err(), "an empty copy");
    assert!(TailRecipe::new(&SEQ, 13).is_err(), "resume behind the end");
    // 14 calls are 84 bytes; the entry holds 80
    assert!(TailRecipe::new(&[copy(0, TAIL_MAX as u8)], 0).is_err());
    assert!(TailRecipe::new(&[copy(0, (TAIL_MAX - 6) as u8)], 0).is_ok());
}

#[test]
fn a_recipe_packs_and_reads_back_and_a_malformed_item_reads_as_none() {
    let steps = [
        TailStep::Copy { offset: 2, len: 4 },
        TailStep::JsrAbs(0x400d_6982),
        TailStep::JmpAbs(0x400d_821e),
    ];
    let r = TailRecipe::new(&steps, 10).unwrap();
    let mut b = [0u8; TAIL_BYTES - 4];
    r.write(&mut b);
    assert_eq!(TailRecipe::read(&b), Some(r));
    assert_eq!(&b[..4], [0, 10, 3, 0]);
    // an unknown kind, a count above the limit, a step the packer would not write
    let mut bad = b;
    bad[4] = 9;
    assert_eq!(TailRecipe::read(&bad), None);
    let mut bad = b;
    bad[2] = TAIL_STEPS_MAX as u8 + 1;
    assert_eq!(TailRecipe::read(&bad), None);
    let mut bad = b;
    bad[4 + 7] = 1; // a copy with a target
    assert_eq!(TailRecipe::read(&bad), None);
    let mut bad = b;
    bad[1] = 99; // resume behind the end
    assert_eq!(TailRecipe::read(&bad), None);
}
