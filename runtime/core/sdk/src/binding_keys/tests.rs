use super::*;

const TRK: u16 = keys::TRK as u16;
const GROUP: u16 = KEY_GROUP_BASE as u16 + 1;

#[test]
fn a_key_or_a_group_is_pressed_with_or_without_a_hold_key() {
    for (hold, press) in [(TRK, 1), (0, keys::COUNT as u16), (TRK, GROUP)] {
        assert_eq!(check(hold, press), Ok(()), "{hold} {press:#x}");
    }
    assert_eq!(check(TRK, (KEY_GROUP_BASE + keys::GROUPS) as u16), Ok(()));
}

#[test]
fn a_number_that_names_no_key_is_refused_whatever_its_low_byte_says() {
    let past = keys::COUNT as u16 + 1;
    for press in [
        0,
        past,
        0x0100,
        0x0110,
        (KEY_GROUP_BASE + keys::GROUPS) as u16 + 1,
    ] {
        assert_eq!(check(TRK, press), Err(KeyFault::Press), "{press:#x}");
    }
    for hold in [past, 0x0110, GROUP] {
        assert_eq!(check(hold, 1), Err(KeyFault::Hold), "{hold:#x}");
    }
    assert_eq!(check(TRK, TRK), Err(KeyFault::Same));
}
