extern crate std;
use super::*;
use std::vec::Vec;

fn body(image: &[u8], relocs: &[u32], bss: u32) -> Vec<u8> {
    let h = BodyHeader {
        entry: 2,
        image: image.len() as u32,
        bss,
        relocs: relocs.len() as u32,
        align: 4,
    };
    let mut b = h.encode().to_vec();
    b.extend_from_slice(image);
    for r in relocs {
        b.extend_from_slice(&r.to_be_bytes());
    }
    b
}

#[test]
fn round_trip_and_sizes() {
    let b = body(&[0; 16], &[4, 8], 40);
    let h = BodyHeader::decode(&b).unwrap();
    assert_eq!(
        (h.entry, h.image, h.bss, h.relocs, h.align),
        (2, 16, 40, 2, 4)
    );
    assert_eq!((h.bytes(), h.memory()), (b.len() as u64, 56));
    assert_eq!(h.reloc_table(&b), &[0, 0, 0, 4, 0, 0, 0, 8]);
}

#[test]
fn the_header_is_read_from_the_first_bytes_of_a_body_of_known_length() {
    let b = body(&[0; 16], &[4, 8], 40);
    assert_eq!(
        BodyHeader::peek(&b[..HEADER_BYTES], b.len() as u32),
        BodyHeader::decode(&b)
    );
    assert_eq!(
        BodyHeader::peek(&b[..HEADER_BYTES - 1], b.len() as u32),
        Err(BodyError::Short)
    );
    assert_eq!(
        BodyHeader::peek(&b[..HEADER_BYTES], b.len() as u32 + 4),
        Err(BodyError::Short)
    );
}

#[test]
fn placement_needs_the_larger_of_the_relocation_table_and_the_bss_after_the_image() {
    let h = |bss, relocs| BodyHeader {
        entry: 2,
        image: 16,
        bss,
        relocs,
        align: 4,
    };
    assert_eq!(h(8, 4).placed_bytes(), 32 + 16 + 16);
    assert_eq!(h(100, 4).placed_bytes(), 32 + 16 + 100);
    assert_eq!(h(0, 0).placed_bytes(), 32 + 16);
    // the body itself always fits
    assert!(h(0, 4).placed_bytes() >= h(0, 4).bytes());
}

#[test]
fn a_header_that_does_not_fit_is_refused() {
    let b = body(&[0; 16], &[4], 0);
    assert_eq!(BodyHeader::decode(&b[..10]), Err(BodyError::Short));
    assert_eq!(BodyHeader::decode(&b[..b.len() - 1]), Err(BodyError::Short));
    let mut bad = b.clone();
    bad[19] = 3; // alignment 3
    assert_eq!(BodyHeader::decode(&bad), Err(BodyError::BadHeader));
    let mut bad = b.clone();
    bad[3] = 16; // the entry is at the end of the image
    assert_eq!(BodyHeader::decode(&bad), Err(BodyError::BadHeader));
}

#[test]
fn relocation_adds_the_base_to_each_named_word() {
    let mut image = [0u8; 12];
    image[0..4].copy_from_slice(&0x10u32.to_be_bytes());
    image[8..12].copy_from_slice(&0x24u32.to_be_bytes());
    relocate(&mut image, &[0, 0, 0, 0, 0, 0, 0, 8], 0x1000).unwrap();
    assert_eq!(word(&image, 0), 0x1010);
    assert_eq!(word(&image, 4), 0);
    assert_eq!(word(&image, 8), 0x1024);
}

#[test]
fn a_relocation_outside_the_image_is_refused() {
    let mut image = [0u8; 8];
    assert_eq!(
        relocate(&mut image, &8u32.to_be_bytes(), 1),
        Err(BodyError::BadReloc)
    );
    assert_eq!(
        relocate(&mut image, &6u32.to_be_bytes(), 1),
        Err(BodyError::BadReloc)
    );
    assert_eq!(image, [0u8; 8]);
}
