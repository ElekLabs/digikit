//! The pixel width and the pixel padding of list text (`<dk/platform/ui_text.h>`), which the MODULES list and the choice popups share.
use std::ffi::{c_char, c_int, CString};

#[link(name = "dkuisample", kind = "static")]
extern "C" {
    fn t_px(s: *const c_char) -> c_int;
    fn t_pad(buf: *mut c_char, size: c_int, px: c_int) -> c_int;
    fn t_pad_spaces(buf: *mut c_char, size: c_int, px: c_int) -> c_int;
    fn t_message_px(s: *const c_char) -> c_int;
    fn t_message_cut(buf: *mut c_char, size: c_int, text: *const c_char);
}

fn px(s: &str) -> i32 {
    let s = CString::new(s).unwrap();
    unsafe { t_px(s.as_ptr()) }
}

/// `text` padded to `width` pixels in a buffer of `size` bytes.
fn padded(text: &str, size: usize, width: i32) -> String {
    let mut buf = vec![0u8; size];
    buf[..text.len()].copy_from_slice(text.as_bytes());
    let n = unsafe { t_pad(buf.as_mut_ptr().cast(), size as c_int, width) } as usize;
    String::from_utf8(buf[..n].to_vec()).unwrap()
}

#[test]
fn widths_follow_the_list_font() {
    assert_eq!(px("AB-_9"), 20);
    assert_eq!(px("A B"), 11);
    assert_eq!(px("A.B~"), 15);
}

#[test]
fn padding_reaches_the_width_with_spaces_and_pad_characters() {
    // a multiple of four: pad characters only
    assert_eq!(padded("AB", 40, 20), "AB\u{1}\u{1}\u{1}");
    // 11 pixels left: a space (3) and two pad characters (8)
    let text = padded("A", 40, 15);
    assert_eq!(px(&text), 15);
    assert!(text.starts_with("A "), "{text:?}");
    // a text that is wide enough gets nothing
    assert_eq!(padded("ABCD", 40, 12), "ABCD");
}

#[test]
fn padding_stops_at_the_buffer() {
    assert_eq!(padded("AB", 5, 100).len(), 4);
}

#[test]
fn space_padding_comes_within_two_pixels_and_never_shows_a_pad_character() {
    let mut buf = vec![0u8; 40];
    buf[..2].copy_from_slice(b"AB");
    let n = unsafe { t_pad_spaces(buf.as_mut_ptr().cast(), 40, 20) } as usize;
    let text = String::from_utf8(buf[..n].to_vec()).unwrap();
    assert_eq!(text, "AB    ");
    assert!(!text.contains('\u{1}'));
    assert!((px(&text) - 20).abs() <= 2);
}

fn message_px(s: &str) -> i32 {
    let s = CString::new(s).unwrap();
    unsafe { t_message_px(s.as_ptr()) }
}

fn message_cut(text: &str) -> String {
    let text = CString::new(text).unwrap();
    let mut buf = vec![0u8; 64];
    unsafe { t_message_cut(buf.as_mut_ptr().cast(), 64, text.as_ptr()) };
    let n = buf.iter().position(|&b| b == 0).unwrap();
    String::from_utf8(buf[..n].to_vec()).unwrap()
}

#[test]
fn message_widths_follow_the_message_font_measured_on_frames() {
    // measured on the rendered frames: the first run ink spans 109 pixels (110 with the gap after T), the second 79 (80)
    assert_eq!(message_px("A FIRST LINE THAT IS MUCH T"), 110);
    assert_eq!(message_px("NEED 3.1M MAX 1.2M"), 80);
}

#[test]
fn a_message_line_is_cut_to_whole_glyphs_inside_the_box_margin() {
    for text in [
        "A FIRST LINE THAT IS MUCH TOO LONG",
        "AND A SECOND LINE THAT IS TOO LONG",
    ] {
        let cut = message_cut(text);
        assert!(text.starts_with(&cut) && cut.len() < text.len());
        assert!(message_px(&cut) <= 104, "{cut:?}");
        let next = &text[..cut.len() + 1];
        assert!(message_px(next) > 104, "{cut:?} could take one more glyph");
    }
    assert_eq!(
        message_cut("A FIRST LINE THAT IS MUCH TOO LONG"),
        "A FIRST LINE THAT IS MUCH"
    );
    // a line that fits stays whole
    assert_eq!(message_cut("NEED 3.1M MAX 1.2M"), "NEED 3.1M MAX 1.2M");
}
