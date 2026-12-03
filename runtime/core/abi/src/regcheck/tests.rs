use super::*;
use dkrt_sdk::{E_FORMAT, E_REG_DEVICE, OK};

const DEVICE: u32 = 2;
const A: u32 = 0xaaaa_0001;
const B: u32 = 0xbbbb_0002;

/// A section of version 2 with the records `(service, kind, length)`, each as long as it says, filled with 0.
fn section(records: &[(u32, u32, u32)]) -> std::vec::Vec<u8> {
    let mut v = std::vec::Vec::new();
    for w in [0x444b_5247u32, VERSION, DEVICE, records.len() as u32] {
        v.extend_from_slice(&w.to_be_bytes());
    }
    for &(service, kind, len) in records {
        v.extend_from_slice(&service.to_be_bytes());
        v.extend_from_slice(&(kind << 16 | len).to_be_bytes());
        v.resize(v.len() + len as usize - RECORD_HEAD, 0);
    }
    v
}

/// The lengths of the kinds service A (kind 1: 16 bytes, kind 2: 24) and service B (kind 1: 12) declare. A kind number is local to its service.
fn lengths(service: u32, kind: u32) -> Option<u32> {
    match (service, kind) {
        (A, 1) => Some(16),
        (A, 2) => Some(24),
        (B, 1) => Some(12),
        _ => None,
    }
}

fn check(sec: &[u8]) -> i32 {
    unsafe { check_layout(sec.as_ptr(), sec.len() as u32, DEVICE, lengths) }
}

#[test]
fn a_section_of_version_2_with_the_declared_kinds_of_each_service_passes() {
    // the same local kind number of two services, each with its own length
    let sec = section(&[(A, 1, 16), (B, 1, 12), (A, 2, 24)]);
    assert_eq!(check(&sec), OK);
    assert_eq!(check(&section(&[])), OK);
}

#[test]
fn a_kind_is_checked_against_the_service_that_owns_it() {
    // kind 2 is A's: with B's name on it, no service declared it
    assert_eq!(check(&section(&[(B, 2, 24)])), E_FORMAT);
    // kind 1 of B is 12 bytes, not A's 16
    assert_eq!(check(&section(&[(B, 1, 16)])), E_FORMAT);
    assert_eq!(check(&section(&[(0xdead_0003, 1, 16)])), E_FORMAT);
}

#[test]
fn another_version_another_device_or_a_torn_section_is_refused() {
    let mut sec = section(&[(A, 1, 16)]);
    // the version of the records of runtime 0.14: a global kind and a 32-bit length
    sec[4..8].copy_from_slice(&1u32.to_be_bytes());
    assert_eq!(check(&sec), E_FORMAT);
    let sec = section(&[(A, 1, 16)]);
    assert_eq!(
        unsafe { check_layout(sec.as_ptr(), sec.len() as u32, DEVICE + 1, lengths) },
        E_REG_DEVICE
    );
    // the last record is cut short, and the section has bytes past its records
    assert_eq!(
        unsafe { check_layout(sec.as_ptr(), sec.len() as u32 - 4, DEVICE, lengths) },
        E_FORMAT
    );
    let mut long = section(&[(A, 1, 16)]);
    long.extend_from_slice(&[0; 4]);
    assert_eq!(check(&long), E_FORMAT);
}

#[test]
fn a_record_head_is_the_service_then_the_kind_and_the_length_of_the_record() {
    let sec = section(&[(A, 2, 24)]);
    let head = &sec[16..24];
    assert_eq!(head, [0xaa, 0xaa, 0x00, 0x01, 0x00, 0x02, 0x00, 0x18]);
}

#[test]
fn a_section_holds_as_many_records_as_its_bytes_do() {
    // the pools of the largest device filled by one module: 8 machines, 16 pages and 48 parameters
    let many = std::vec![(A, 1, 16); 72];
    assert_eq!(check(&section(&many)), OK);
    // a count that the section's bytes cannot hold is refused before the walk
    let mut sec = section(&[(A, 1, 16)]);
    sec[12..16].copy_from_slice(&u32::MAX.to_be_bytes());
    assert_eq!(check(&sec), E_FORMAT);
}
