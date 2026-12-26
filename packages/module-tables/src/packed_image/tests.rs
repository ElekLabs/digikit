use super::PackedImage;
use crate::{Fault, Memory};

#[test]
fn a_pointer_is_told_from_a_number_by_its_relocation() {
    let image = [0, 0, 0, 0, 0, 0, 0, 5, 0, 0, 0, 8, 0, 0, 0, 0];
    let relocs = [(0, 0), (8, 1 << 24)];
    let m = PackedImage::new(&image, &relocs);
    // offset 0 with a relocation is a pointer to the start of the image
    assert_eq!(m.pointer(0), Ok(Some(0)));
    assert_eq!(m.pointer(4), Err(Fault::Bare(5)));
    assert_eq!(m.pointer(8), Err(Fault::Import));
    assert_eq!(m.pointer(12), Ok(None));
    assert_eq!(m.plain(4), Ok(5));
    assert_eq!(m.plain(0), Err(Fault::Pointer));
    assert_eq!(m.word(13), Err(Fault::Outside));
    assert_eq!(m.word(u32::MAX), Err(Fault::Outside));
}

#[test]
fn a_text_needs_its_end_inside_the_image() {
    let m = PackedImage::new(b"abc\0de", &[]);
    assert_eq!(m.text(0, 3), Ok(&b"abc"[..]));
    assert_eq!(m.text(0, 2), Err(Fault::NoEnd));
    assert_eq!(m.text(4, 8), Err(Fault::NoEnd));
    assert_eq!(m.text(6, 8), Err(Fault::NoEnd));
    assert_eq!(m.text(7, 8), Err(Fault::Outside));
}

#[test]
fn the_image_ends_where_its_bss_begins() {
    let image = [0; 8];
    let m = PackedImage::new(&image, &[]);
    assert!(m.contains(4, 4));
    assert!(!m.contains(4, 5));
    assert!(m.is_code(7));
    assert!(!m.is_code(8));
    // known: an odd address reads and can be a function, though the loaded module refuses both
    assert!(m.is_code(3));
    assert_eq!(m.word(1), Ok(0));
}
