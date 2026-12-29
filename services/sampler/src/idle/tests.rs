use super::*;

/// The words of the counting loop at 0x100: `addq.l #1,(counter).l; bra.s 0x100`.
fn counting(a: u32) -> u16 {
    match a {
        0x100 => COUNT_UP,
        0x106 => BACK_TO_COUNT,
        _ => 0,
    }
}

#[test]
fn both_instructions_of_the_counting_loop_and_a_branch_to_self_are_idle() {
    assert!(is_idle_loop(0x100, counting));
    assert!(is_idle_loop(0x106, counting));
    assert!(is_idle_loop(0x200, |_| BRANCH_TO_SELF));
}

#[test]
fn a_counter_without_the_branch_back_is_not_idle() {
    assert!(!is_idle_loop(0x100, |a| if a == 0x100 {
        COUNT_UP
    } else {
        0
    }));
    assert!(!is_idle_loop(0x106, |a| if a == 0x106 {
        BACK_TO_COUNT
    } else {
        0
    }));
}
