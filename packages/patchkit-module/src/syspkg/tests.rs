use super::*;
use dkrt_abi::resident::{RESIDENT_MAJOR, RESIDENT_MINOR};

/// A package file of a body with `relocs` relocation words, an image of 64 bytes and `bss` bytes of bss.
fn package(relocs: u32, bss: u32) -> Vec<u8> {
    let header = BodyHeader {
        entry: 0,
        image: 64,
        bss,
        relocs,
        align: 4,
    };
    let mut body = header.encode().to_vec();
    body.extend_from_slice(&[0; 64]);
    for i in 0..relocs {
        body.extend_from_slice(&(4 * (i + 1)).to_be_bytes());
    }
    pack(&body, RESIDENT_MAJOR, RESIDENT_MINOR).unwrap()
}

#[test]
fn the_artifact_reports_the_bytes_stage_1_asks_the_heap_for() {
    // bss larger than the relocation table: the bss area holds the table, so it counts once
    let a = Artifact::from_bytes(package(2, 100)).unwrap();
    assert_eq!(a.placed_bytes(), 32 + 64 + 100);
    // a relocation table larger than the bss
    let a = Artifact::from_bytes(package(3, 4)).unwrap();
    assert_eq!(a.placed_bytes(), 32 + 64 + 12);
}
