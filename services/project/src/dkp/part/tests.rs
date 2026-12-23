use super::*;
use dkrt_sdk::settings::get32;
use std::boxed::Box;
use std::vec::Vec;

const DEV: u16 = 0x1234;

fn image() -> Box<Image> {
    let mut i = Box::new(Image::new());
    reset(&mut i.0, DEV, 3, &[b'P'; 16], 77);
    i
}

fn used(b: &[u8]) -> usize {
    get32(b, FMT.o_used()) as usize
}

fn write(b: &mut [u8], tag: u8, bytes: &[u8]) {
    let at = part(b, tag).len();
    let w = part_splice(b, tag, 0, at, bytes.len()).unwrap();
    b[w].copy_from_slice(bytes);
}

#[test]
fn a_part_is_created_grown_shrunk_and_removed() {
    let mut i = image();
    let b = &mut i.0;
    assert_eq!(part(b, 3), b"");
    write(b, 3, b"v1abc");
    assert_eq!(part(b, 3), b"v1abc");
    assert_eq!(used(b), HEADER + 3 + 5);
    let w = part_splice(b, 3, 5, 0, 2).unwrap();
    b[w].copy_from_slice(b"de");
    assert_eq!(part(b, 3), b"v1abcde");
    let w = part_splice(b, 3, 2, 4, 0).unwrap();
    assert!(w.is_empty());
    assert_eq!(part(b, 3), b"v1e");
    part_splice(b, 3, 0, 3, 0).unwrap();
    assert_eq!(used(b), HEADER);
    assert!(!has_data(b));
}

#[test]
fn the_window_keeps_old_bytes_and_zeroes_added_ones() {
    let mut i = image();
    let b = &mut i.0;
    write(b, 3, b"abcd");
    let w = part_splice(b, 3, 1, 2, 4).unwrap();
    assert_eq!(&b[w], [b'b', b'c', 0, 0]);
    assert_eq!(part(b, 3), [b'a', b'b', b'c', 0, 0, b'd']);
}

#[test]
fn sections_behind_the_part_move_and_stay_whole() {
    let mut i = image();
    let b = &mut i.0;
    put(b, Room::whole(), b"a/b", b"k", b"value").unwrap();
    write(b, 3, b"first");
    put(b, Room::whole(), b"c/d", b"k", b"other").unwrap();
    write(b, 3, b"a longer first part");
    assert_eq!(get(b, b"a/b", b"k", &mut [0; 8]), 5);
    let mut out = [0u8; 8];
    assert_eq!(get(b, b"c/d", b"k", &mut out), 5);
    assert_eq!(&out[..5], b"other");
    seal(b, 1);
    assert!(check(b, DEV).is_ok());
}

#[test]
fn a_part_alone_is_data_and_survives_the_codec() {
    let mut i = image();
    let b = &mut i.0;
    assert!(!has_data(b));
    write(b, 4, &[9, 1, 2, 3]);
    assert!(has_data(b));
    seal(b, 1);
    assert!(check(b, DEV).is_ok());
    assert_eq!(part(b, 4), [9, 1, 2, 3]);
}

#[test]
fn a_part_that_does_not_fit_leaves_the_image_as_it_was() {
    let mut i = image();
    let b = &mut i.0;
    put(b, Room::whole(), b"a/b", b"k", &[1u8; 1000]).unwrap();
    let before: Vec<u8> = b[..used(b)].to_vec();
    let free = AREA - used(b);
    let wanted = free + 1 - 3;
    assert_eq!(
        part_splice(b, 3, 0, 0, wanted).err(),
        Some(Refused::Full {
            wanted: wanted + 3,
            free
        })
    );
    assert_eq!(&b[..used(b)], &before[..]);
    // exactly what is free fits
    assert!(part_splice(b, 3, 0, 0, free - 3).is_ok());
    assert_eq!(used(b), AREA);
}

#[test]
fn a_range_outside_the_part_or_a_tag_of_the_file_is_refused() {
    let mut i = image();
    let b = &mut i.0;
    write(b, 3, b"abc");
    assert_eq!(part_splice(b, 3, 4, 0, 1).err(), Some(Refused::Range));
    assert_eq!(part_splice(b, 3, 2, 2, 0).err(), Some(Refused::Range));
    assert_eq!(
        part_splice(b, 3, 0, 0, 0x1_0000).err(),
        Some(Refused::Range)
    );
    assert_eq!(
        part_splice(b, TAG_DATA, 0, 0, 1).err(),
        Some(Refused::Range)
    );
    assert_eq!(part(b, TAG_DATA), b"");
    assert_eq!(part(b, 3), b"abc");
}

#[test]
fn another_tag_is_kept_unchanged_when_a_part_is_edited() {
    let mut i = image();
    let b = &mut i.0;
    write(b, 9, &[200, 1, 2]);
    write(b, 3, b"abc");
    write(b, 3, b"a much longer part than before");
    part_splice(b, 3, 0, 30, 0).unwrap();
    assert_eq!(part(b, 9), [200, 1, 2]);
    seal(b, 1);
    assert!(check(b, DEV).is_ok());
}

#[test]
fn two_sections_of_one_tag_are_kept_and_the_window_uses_the_first() {
    let mut i = image();
    let b = &mut i.0;
    write(b, 3, b"abc");
    let at = used(b);
    b[at..at + 4].copy_from_slice(&[3, 0, 1, 7]);
    dkrt_sdk::settings::put32(b, FMT.o_used(), (at + 4) as u32);
    seal(b, 1);
    assert!(
        check(b, DEV).is_ok(),
        "main skips an unknown tag, twice too"
    );
    assert_eq!(part(b, 3), b"abc");
    write(b, 3, b"longer first");
    assert_eq!(part(b, 3), b"longer first");
    let end = used(b);
    assert_eq!(
        &b[end - 4..end],
        [3, 0, 1, 7],
        "the second one is unchanged"
    );
}

#[test]
fn a_huge_count_is_refused_before_any_sum_and_changes_nothing() {
    let mut i = image();
    let b = &mut i.0;
    write(b, 3, b"abc");
    let before: Vec<u8> = b[..used(b)].to_vec();
    // on 32 bits a sum of such counts wraps: each is judged alone first
    for huge in [usize::MAX, u32::MAX as usize, 0x8000_0000, 0x1_0000] {
        assert_eq!(part_splice(b, 3, 0, 0, huge).err(), Some(Refused::Range));
        assert_eq!(part_splice(b, 3, 0, huge, 0).err(), Some(Refused::Range));
        assert_eq!(part_splice(b, 3, huge, 0, 0).err(), Some(Refused::Range));
        assert_eq!(part_splice(b, 3, 1, 1, huge).err(), Some(Refused::Range));
        assert_eq!(part_splice(b, 9, 0, 0, huge).err(), Some(Refused::Range));
    }
    // the largest part that is allowed is judged by the room, not by a wrap
    assert!(matches!(
        part_splice(b, 3, 0, 0, 0xffff - 3),
        Err(Refused::Full { .. })
    ));
    assert_eq!(&b[..used(b)], &before[..]);
}
