use super::{TrackType, SOUND_TYPE};

#[test]
fn a_byte_type_is_read_from_the_array_or_from_the_smoothers_input() {
    let mut input = [0u8; 32];
    input[4 + 2 * 3] = 9;
    let array = [1u8, 2, 3];
    let kind = TrackType::Byte { at: 4, stride: 3 };
    // SAFETY: both arrays hold the bytes read
    unsafe {
        assert_eq!(kind.of(2, input.as_ptr(), core::ptr::null()), Some(9));
        let list = TrackType::Byte { at: 0, stride: 1 };
        assert_eq!(list.of(1, input.as_ptr(), array.as_ptr()), Some(2));
    }
}

#[test]
fn a_kit_sound_type_is_the_sound_that_the_copy_names_else_the_kits() {
    let mut kit = [0u8; 0x34 + 2 * 0x450];
    kit[0x34 + 0x450 + SOUND_TYPE] = 7;
    let mut lock = [0u8; 0x100];
    lock[SOUND_TYPE] = 8;
    let mut at: [*const u8; 4] = [core::ptr::null(); 4];
    // SAFETY: the sounds hold the bytes read
    unsafe {
        let of = |at: &[*const u8; 4], track| {
            TrackType::KitSound.of(track, core::ptr::null(), at.as_ptr().cast())
        };
        assert_eq!(of(&at, 1), None, "no kit");
        at[0] = kit.as_ptr();
        assert_eq!(of(&at, 1), Some(7), "the kit's sound");
        at[3] = lock.as_ptr();
        assert_eq!(of(&at, 1), Some(8), "the sound of a sound lock");
    }
}
