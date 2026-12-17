//! The three structs that the view pool shares with C have the layout of the C structs: size and the offset of each field, as tests/c/view_layout.c reports them; the constants that the crates copy from the C headers have the C values.
extern crate dkui_host as _;

use dkrt_input_keys::KeyFlags;
use dkrt_ui_views::{InputEvent, SlotIndex, ViewDesc, ViewFirmware};
use std::ffi::c_int;

extern "C" {
    fn lay_desc(field: c_int) -> usize;
    fn lay_event(field: c_int) -> usize;
    fn lay_firmware(field: c_int) -> usize;
    fn lay_const(which: c_int) -> u32;
}

fn assert_layout(c: unsafe extern "C" fn(c_int) -> usize, size: usize, offsets: &[usize]) {
    assert_eq!(unsafe { c(0) }, size, "size");
    for (i, offset) in offsets.iter().enumerate() {
        assert_eq!(unsafe { c(i as c_int + 1) }, *offset, "field {i}");
    }
}

#[test]
fn the_view_desc_is_dk_ui_view_desc() {
    assert_layout(
        lay_desc,
        std::mem::size_of::<ViewDesc>(),
        &ViewDesc::OFFSETS,
    );
}

#[test]
fn the_input_event_is_dk_input_event() {
    assert_layout(
        lay_event,
        std::mem::size_of::<InputEvent>(),
        &InputEvent::OFFSETS,
    );
}

#[test]
fn the_view_firmware_is_ui_view_fw() {
    assert_layout(
        lay_firmware,
        std::mem::size_of::<ViewFirmware>(),
        &ViewFirmware::OFFSETS,
    );
}

/// The u32 at `offset` of a plain-data struct.
fn word_at<T>(value: &T, offset: usize) -> u32 {
    // SAFETY: the offsets are the `repr(C)` field offsets of u32 fields (the layout tests above), inside `value`.
    unsafe {
        *std::ptr::from_ref(value)
            .cast::<u8>()
            .add(offset)
            .cast::<u32>()
    }
}

#[test]
fn the_pool_has_dk_ui_views_slots() {
    let views = unsafe { lay_const(0) };
    assert_eq!(SlotIndex::ALL.len() as u32, views);
    assert!(SlotIndex::from_number(views - 1).is_some());
    assert!(SlotIndex::from_number(views).is_none());
}

#[test]
fn the_overlay_flag_is_dk_ui_view_overlay() {
    let overlay = unsafe { lay_const(1) };
    let mut desc = ViewDesc::EMPTY;
    assert!(!desc.is_overlay());
    // SAFETY: the first field of the desc is its u32 `flags`.
    unsafe {
        *std::ptr::from_mut(&mut desc)
            .cast::<u8>()
            .add(ViewDesc::OFFSETS[0])
            .cast::<u32>() = overlay;
    }
    assert!(desc.is_overlay());
    assert_eq!(desc.flags(), overlay);
}

#[test]
fn the_input_kinds_are_dk_input_key_and_encoder() {
    let at = InputEvent::OFFSETS[0];
    assert_eq!(word_at(&InputEvent::key(3, true), at), unsafe {
        lay_const(2)
    });
    assert_eq!(word_at(&InputEvent::encoder(0, 1, 0), at), unsafe {
        lay_const(3)
    });
}

#[test]
fn the_key_flags_are_dk_ui_key_down_and_synthetic() {
    assert!(KeyFlags::new(unsafe { lay_const(4) }).is_press());
    assert!(!KeyFlags::new(0).is_press());
    assert_eq!(KeyFlags::synthetic_up().raw(), unsafe { lay_const(5) });
}
