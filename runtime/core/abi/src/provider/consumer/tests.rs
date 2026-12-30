extern crate std;
use super::*;
use std::vec::Vec;

#[test]
fn records_of_a_kind_in_file_order() {
    let recs: &[(u32, u32, &[u8])] = &[(S, 1, b"a"), (S, 2, b"x"), (S, 1, b"b"), (T, 1, b"other")];
    let c = Consumer::new(ConsumerId::new(3), recs);
    assert_eq!(c.id().get(), 3);
    let got: Vec<&[u8]> = c.records(S, 1).collect();
    assert_eq!(got, [&b"a"[..], &b"b"[..]]);
    assert_eq!(c.records(S, 9).count(), 0);
    // the same local number of another service is another kind
    assert_eq!(c.records(T, 1).collect::<Vec<_>>(), [&b"other"[..]]);
}

/// Two services' name hashes.
const S: u32 = 0x1111_1111;
const T: u32 = 0x2222_2222;

/// A `register` section as the registry walker has it: 16 header bytes (magic, version, device, count), then (service hash, local kind, whole length, body) records.
fn section(records: &[(u32, u32, &[u8])]) -> Vec<u8> {
    let mut v = std::vec![0u8; 16];
    v[12..16].copy_from_slice(&(records.len() as u32).to_be_bytes());
    for (service, kind, body) in records {
        v.extend((*service).to_be_bytes());
        v.extend((*kind << 16 | (body.len() as u32 + 8)).to_be_bytes());
        v.extend(*body);
    }
    v
}

#[test]
fn a_section_gives_its_base_and_the_bodies_of_a_kind_in_file_order() {
    let reg = section(&[
        (S, 7, b"one"),
        (S, 8, b"mid"),
        (T, 7, b"alien"),
        (S, 7, b"two!"),
        (S, 9, b""),
    ]);
    let c = unsafe { Consumer::of_section(ConsumerId::new(2), reg.as_ptr(), 0x4000, 0x300) };
    assert_eq!((c.id().get(), c.base()), (2, 0x4000));
    let got: Vec<&[u8]> = c.records(S, 7).collect();
    assert_eq!(got, [&b"one"[..], &b"two!"[..]]);
    assert_eq!(c.records(S, 9).collect::<Vec<_>>(), [&b""[..]]);
    assert_eq!(c.records(S, 1).count(), 0);
    assert_eq!(c.records(T, 7).collect::<Vec<_>>(), [&b"alien"[..]]);
}

#[test]
fn a_consumer_without_a_section_has_no_records() {
    let c = unsafe { Consumer::of_section(ConsumerId::new(1), core::ptr::null(), 0, 0) };
    assert_eq!(c.records(S, 7).count(), 0);
}

#[test]
fn the_image_is_the_half_open_range_from_the_base_and_a_list_consumer_has_an_empty_one() {
    let c = unsafe { Consumer::of_section(ConsumerId::new(1), core::ptr::null(), 0x4000, 0x300) };
    assert_eq!(c.image(), 0x4000..0x4300);
    let top =
        unsafe { Consumer::of_section(ConsumerId::new(1), core::ptr::null(), u32::MAX - 4, 0x300) };
    assert_eq!(top.image(), u32::MAX - 4..u32::MAX);
    assert!(Consumer::new(ConsumerId::new(1), &[]).image().is_empty());
}
