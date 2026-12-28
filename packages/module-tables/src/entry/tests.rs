use super::Entry;
use crate::{Fault, PackedImage};

/// An entry of 16 bytes (size, code, text, a word), then the text. An entry of an older SDK stops at 8.
fn image(size: u32, code: u32) -> Vec<u8> {
    let mut image: Vec<u8> = [size, code, 16, 7]
        .iter()
        .flat_map(|w| w.to_be_bytes())
        .collect();
    image.extend_from_slice(b"hi\0\0");
    image
}

#[test]
fn one_entry_reads_its_size_a_checked_function_and_an_optional_text() {
    let image = image(16, 2);
    let memory = PackedImage::new(&image, &[(4, 0), (8, 0)]);
    let entry = Entry::read(&memory, 0).unwrap();
    assert_eq!(entry.size(), 16);
    assert_eq!(entry.code(&memory, 4), Ok(Some(2)));
    assert_eq!(entry.text(&memory, 8, 8), Ok(Some(&b"hi"[..])));
    assert_eq!(entry.word(&memory, 12), Ok(7));
}

#[test]
fn a_function_outside_the_image_is_refused() {
    let image = image(16, 100);
    let memory = PackedImage::new(&image, &[(4, 0)]);
    let entry = Entry::read(&memory, 0).unwrap();
    assert_eq!(entry.code(&memory, 4), Err(Fault::NotCode(100)));
}

#[test]
fn a_field_that_a_shorter_entry_does_not_have_reads_as_nothing() {
    let image = image(8, 2);
    let memory = PackedImage::new(&image, &[(4, 0), (8, 0)]);
    let entry = Entry::read(&memory, 0).unwrap();
    assert!(entry.has(4));
    assert!(!entry.has(8));
    assert_eq!(entry.text(&memory, 8, 8), Ok(None));
    assert_eq!(entry.word(&memory, 12), Ok(0));
    assert_eq!(entry.pointer(&memory, 8), Ok(None));
}
