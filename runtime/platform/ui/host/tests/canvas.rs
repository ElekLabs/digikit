//! The canvas of core/ui: top-left origin for every call, converted in one place, and clipped to the screen.
use dkui_host::session;
use std::ffi::{c_char, c_int, CStr, CString};

extern "C" {
    fn cv_begin(rect_from_bottom: c_int);
    fn cv_end();
    fn cv_log() -> *const c_char;
    fn cv_width() -> u32;
    fn cv_height() -> u32;
    fn cv_text(x: c_int, y: c_int, s: *const c_char);
    fn cv_fill(x0: c_int, y0: c_int, x1: c_int, y1: c_int, c: c_int);
    fn cv_invert(x0: c_int, y0: c_int, x1: c_int, y1: c_int);
    fn cv_frame(x0: c_int, y0: c_int, x1: c_int, y1: c_int, c: c_int);
    fn cv_text_width(s: *const c_char) -> c_int;
    fn cv_text_in(x: c_int, y: c_int, font: c_int, s: *const c_char);
    fn cv_text_width_in(font: c_int, s: *const c_char) -> c_int;
    fn cv_blit_begin();
    fn cv_blit(columns: *const u32, w: u32, h: u32, x: c_int, y: c_int);
    fn cv_glyph(g: *const Glyph, frame: u32, x: c_int, y: c_int);
}

/// `dk_glyph` of <dk/design/glyph.h> on a 64-bit host (the pointers are native).
#[repr(C)]
struct Glyph {
    w: u8,
    h: u8,
    kind: u8,
    range: u8,
    frame_count: u16,
    value_count: u16,
    state_count: u16,
    reserved: u16,
    frames: *const u32,
    value_map: *const u16,
    state_names: *const *const c_char,
}

fn log() -> Vec<String> {
    unsafe { CStr::from_ptr(cv_log()) }
        .to_string_lossy()
        .lines()
        .map(String::from)
        .collect()
}

fn text(x: i32, y: i32, s: &str) {
    let s = CString::new(s).unwrap();
    unsafe { cv_text(x, y, s.as_ptr()) }
}

#[test]
fn the_canvas_has_the_size_of_the_screen() {
    let _g = session();
    unsafe { cv_begin(0) };
    assert_eq!(unsafe { (cv_width(), cv_height()) }, (128, 64));
    unsafe { cv_end() };
}

#[test]
fn text_y_is_the_top_row_and_the_firmware_gets_the_bottom_edge_counted_up() {
    let _g = session();
    unsafe { cv_begin(0) };
    text(3, 0, "A"); // top row 0, 6 rows high: bottom edge at 58 up from the bottom
    text(3, 58, "B"); // last 6 rows of the screen: bottom edge at row 0
    assert_eq!(log(), ["T 3 58 A", "T 3 0 B"]);
    unsafe { cv_end() };
}

#[test]
fn text_off_the_screen_is_dropped_and_text_that_touches_it_goes_on() {
    let _g = session();
    unsafe { cv_begin(0) };
    text(0, 64, "A"); // below
    text(0, -6, "A"); // above (its 6 rows end at -1)
    text(128, 10, "A"); // right of the screen
    text(-4, 10, "A"); // 4 wide, ends at x = 0: nothing on the screen
    text(0, 10, "");
    assert!(log().is_empty());
    text(-3, 10, "A"); // one column on the screen
    text(0, -5, "A"); // one row on the screen
    assert_eq!(log().len(), 2);
    unsafe { cv_end() };
}

#[test]
fn fill_is_clipped_and_takes_its_corners_in_any_order() {
    let _g = session();
    unsafe { cv_begin(0) };
    unsafe { cv_fill(10, 20, 5, 2, 1) };
    unsafe { cv_fill(-10, -10, 500, 500, 0) };
    unsafe { cv_fill(200, 0, 300, 10, 1) }; // outside
    unsafe { cv_fill(-5, -5, -1, 3, 1) }; // outside
    assert_eq!(log(), ["F 5 2 10 20 1", "F 0 0 127 63 0"]);
    unsafe { cv_end() };
}

#[test]
fn rectangle_rows_follow_the_firmware_origin_when_it_counts_from_the_bottom() {
    let _g = session();
    unsafe { cv_begin(1) };
    unsafe { cv_fill(0, 0, 9, 0, 1) }; // the top row is the firmware's row 63
    unsafe { cv_invert(0, 60, 9, 63) }; // the last four rows are rows 0..3
    unsafe { cv_fill(0, 2, 9, 5, 1) };
    assert_eq!(log(), ["F 0 63 9 63 1", "I 0 0 9 3", "F 0 58 9 61 1"]);
    unsafe { cv_end() };
}

#[test]
fn invert_is_clipped_to_the_screen() {
    let _g = session();
    unsafe { cv_begin(0) };
    unsafe { cv_invert(120, 60, 140, 70) };
    assert_eq!(log(), ["I 120 60 127 63"]);
    unsafe { cv_end() };
}

#[test]
fn a_frame_is_four_lines_without_overlap() {
    let _g = session();
    unsafe { cv_begin(0) };
    unsafe { cv_frame(10, 20, 30, 40, 1) };
    assert_eq!(
        log(),
        [
            "F 10 20 30 20 1",
            "F 10 40 30 40 1",
            "F 10 21 10 39 1",
            "F 30 21 30 39 1"
        ]
    );
    unsafe { cv_end() };
}

#[test]
fn a_frame_that_leaves_the_screen_draws_only_the_edges_on_it() {
    let _g = session();
    unsafe { cv_begin(0) };
    unsafe { cv_frame(-10, -10, 20, 20, 1) };
    // the top and the left edge are off the screen; the bottom and the right edge are on it and cut at the screen's edge
    assert_eq!(log(), ["F 0 20 20 20 1", "F 20 0 20 19 1"]);
    unsafe { cv_end() };
}

#[test]
fn a_one_pixel_frame_and_a_thin_frame() {
    let _g = session();
    unsafe { cv_begin(0) };
    unsafe { cv_frame(5, 5, 5, 5, 1) };
    unsafe { cv_frame(5, 8, 9, 9, 0) };
    assert_eq!(log(), ["F 5 5 5 5 1", "F 5 8 9 8 0", "F 5 9 9 9 0"]);
    unsafe { cv_end() };
}

#[test]
fn text_width_asks_the_firmware_and_null_is_zero() {
    let _g = session();
    unsafe { cv_begin(0) };
    assert_eq!(unsafe { cv_text_width(c"ABC".as_ptr()) }, 12);
    assert_eq!(unsafe { cv_text_width(std::ptr::null()) }, 0);
    unsafe { cv_end() };
}

#[test]
fn after_the_draw_the_canvas_does_nothing() {
    let _g = session();
    unsafe { cv_begin(0) };
    unsafe { cv_end() };
    text(0, 0, "A");
    unsafe { cv_fill(0, 0, 5, 5, 1) };
    unsafe { cv_frame(0, 0, 5, 5, 1) };
    assert_eq!(unsafe { cv_text_width(c"A".as_ptr()) }, 0);
    assert!(log().is_empty());
}

fn text_in(x: i32, y: i32, font: i32, s: &str) {
    let s = CString::new(s).unwrap();
    unsafe { cv_text_in(x, y, font, s.as_ptr()) }
}

#[test]
fn large_text_y_is_the_top_row_of_its_taller_box() {
    let _g = session();
    unsafe { cv_begin(0) };
    text_in(3, 0, 1, "A"); // top row 0, 15 rows high: the bottom edge is 49 up from the bottom
    text_in(3, 49, 1, "B"); // the last 15 rows: bottom edge at row 0
    text_in(3, 10, 0, "C"); // the small font keeps its 6 rows: 64 - 10 - 6
    assert_eq!(log(), ["L 3 49 A", "L 3 0 B", "T 3 48 C"]);
    unsafe { cv_end() };
}

#[test]
fn large_text_is_clipped_by_its_own_height_and_width() {
    let _g = session();
    unsafe { cv_begin(0) };
    text_in(0, 64, 1, "A"); // below
    text_in(0, -15, 1, "A"); // above: its 15 rows end at -1
    text_in(128, 0, 1, "A"); // right of the screen
    text_in(-8, 0, 1, "A"); // 8 wide, ends at x = 0
    text_in(0, 0, 1, "");
    assert!(log().is_empty());
    text_in(-7, 0, 1, "A"); // one column on the screen
    text_in(0, -14, 1, "A"); // one row on the screen
                             // a small text at the same y is 6 rows high: -14 is off the screen for it
    text_in(0, -14, 0, "A");
    assert_eq!(log().len(), 2);
    unsafe { cv_end() };
}

#[test]
fn text_width_in_asks_the_firmware_with_the_font() {
    let _g = session();
    unsafe { cv_begin(0) };
    assert_eq!(unsafe { cv_text_width_in(0, c"ABC".as_ptr()) }, 12);
    assert_eq!(unsafe { cv_text_width_in(1, c"ABC".as_ptr()) }, 24);
    assert_eq!(
        unsafe { cv_text_width(c"ABC".as_ptr()) },
        12,
        "text_width stays small"
    );
    assert_eq!(unsafe { cv_text_width_in(1, std::ptr::null()) }, 0);
    // a font number the canvas does not know is the small font
    assert_eq!(unsafe { cv_text_width_in(7, c"ABC".as_ptr()) }, 12);
    unsafe { cv_end() };
}

/// Two frames of a 2 x 3 glyph: frame 0 is a dot over a full column, frame 1 two single dots (bit 31 is the top row of the glyph).
const FRAMES: [u32; 4] = [0x8000_0000, 0xe000_0000, 0x4000_0000, 0x2000_0000];

fn glyph() -> Glyph {
    Glyph {
        w: 2,
        h: 3,
        kind: 0,
        range: 0,
        frame_count: 2,
        value_count: 0,
        state_count: 0,
        reserved: 0,
        frames: FRAMES.as_ptr(),
        value_map: std::ptr::null(),
        state_names: std::ptr::null(),
    }
}

#[test]
fn a_glyph_frame_is_blitted_as_a_one_band_bitmap_turned_bottom_up_with_its_lit_pixels_as_the_mask()
{
    let _g = session();
    unsafe { cv_blit_begin() };
    let g = glyph();
    unsafe { cv_glyph(&g, 0, 10, 5) };
    unsafe { cv_glyph(&g, 1, 10, 5) };
    // y_up is the screen height less the top row less the glyph height; a glyph row r lands in bit r + 29 of a turned word
    assert_eq!(
        log(),
        [
            "B 10 56 vptr abcd 2x3 bands 1 20000000/20000000 e0000000/e0000000",
            "B 10 56 vptr abcd 2x3 bands 1 40000000/40000000 80000000/80000000",
        ]
    );
    unsafe { cv_end() };
}

#[test]
fn a_glyph_frame_past_the_last_is_the_last_and_a_bad_glyph_draws_nothing() {
    let _g = session();
    unsafe { cv_blit_begin() };
    let mut g = glyph();
    unsafe { cv_glyph(&g, 9, 0, 0) };
    assert_eq!(log().len(), 1);
    assert!(log()[0].contains("40000000/40000000 80000000/80000000"));
    g.frame_count = 0;
    unsafe { cv_glyph(&g, 0, 0, 0) };
    unsafe { cv_glyph(std::ptr::null(), 0, 0, 0) };
    assert_eq!(log().len(), 1);
    unsafe { cv_end() };
}

#[test]
fn a_bitmap_is_cut_to_the_screen_by_columns_and_rows() {
    let _g = session();
    unsafe { cv_blit_begin() };
    let cols = [0xe000_0000u32, 0xe000_0000, 0xe000_0000];
    unsafe { cv_blit(cols.as_ptr(), 3, 3, -1, 0) }; // the first column is off the screen
    unsafe { cv_blit(cols.as_ptr(), 3, 3, 126, 0) }; // the last column is off the screen
    unsafe { cv_blit(cols.as_ptr(), 1, 3, 0, -1) }; // the top row is off the screen: rows 1 and 2 stay
    unsafe { cv_blit(cols.as_ptr(), 1, 3, 0, 63) }; // only the top row of the bitmap is on the screen
    unsafe { cv_blit(cols.as_ptr(), 3, 3, 128, 0) }; // all off
    unsafe { cv_blit(cols.as_ptr(), 3, 33, 0, 0) }; // taller than a band: refused
    assert_eq!(
        log(),
        [
            "B 0 61 vptr abcd 2x3 bands 1 e0000000/e0000000 e0000000/e0000000",
            "B 126 61 vptr abcd 2x3 bands 1 e0000000/e0000000 e0000000/e0000000",
            "B 0 62 vptr abcd 1x3 bands 1 c0000000/c0000000",
            "B 0 -2 vptr abcd 1x3 bands 1 20000000/20000000",
        ]
    );
    unsafe { cv_end() };
}

#[test]
fn extreme_module_coordinates_are_cut_to_the_screen_without_overflow() {
    let _g = session();
    unsafe { cv_blit_begin() };
    let (lo, hi) = (i32::MIN, i32::MAX);
    let cols = [0x8000_0000u32; 2];
    for (x, y) in [(lo, lo), (lo, hi), (hi, lo), (hi, hi), (lo, 0), (0, lo)] {
        unsafe { cv_blit(cols.as_ptr(), 2, 1, x, y) };
        text(x, y, "A");
        unsafe { cv_text_in(x, y, 1, c"A".as_ptr()) };
        unsafe { cv_frame(x, y, x, y, 1) };
        unsafe { cv_fill(x, y, x, y, 1) };
        unsafe { cv_glyph(&glyph(), 0, x, y) };
    }
    unsafe { cv_frame(lo, lo, hi, hi, 1) }; // the edges are far off the screen
    assert!(log().is_empty(), "{:?}", log());
    unsafe { cv_end() };
}
