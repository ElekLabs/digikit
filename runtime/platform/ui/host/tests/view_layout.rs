//! The three structs that the view pool shares with C have the layout of the C structs: size and the offset of each field, as tests/c/view_layout.c reports them.
extern crate dkui_host as _;

use dkrt_ui_views::{InputEvent, TopPage, ViewDesc, ViewFirmware};
use std::ffi::c_int;

extern "C" {
    fn lay_desc(field: c_int) -> usize;
    fn lay_event(field: c_int) -> usize;
    fn lay_firmware(field: c_int) -> usize;
    fn lay_top_page(field: c_int) -> usize;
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

#[test]
fn the_top_page_is_ui_top_page() {
    assert_layout(
        lay_top_page,
        std::mem::size_of::<TopPage>(),
        &TopPage::OFFSETS,
    );
}
