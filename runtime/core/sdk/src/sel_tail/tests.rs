extern crate std;
use super::*;
use crate::sel::{self, Record};

fn path(n: usize) -> [u8; SEL_PATH] {
    let mut p = [0u8; SEL_PATH];
    let s = std::format!("modules/machine/a-m{n}.dkm");
    p[..s.len()].copy_from_slice(s.as_bytes());
    p
}

fn file(n: usize, slot: u32) -> (std::vec::Vec<u8>, TailRef, std::vec::Vec<[u8; SEL_PATH]>) {
    let paths: std::vec::Vec<_> = (0..n).map(path).collect();
    let mut out = std::vec![0u8; Tail::bytes(n)];
    let r = Tail::encode(&paths, slot, &mut out);
    (out, r, paths)
}

#[test]
fn a_tail_round_trips_at_one_path_and_at_the_ceiling() {
    for n in [1, 2, TAIL_CEIL] {
        let (bytes, r, paths) = file(n, 1);
        let t = Tail::decode(&bytes, r.tag).expect("a good tail");
        assert_eq!(t.count(), n);
        for (k, p) in paths.iter().enumerate() {
            assert_eq!(t.path(k), p);
        }
    }
    assert_eq!(
        MAX_BYTES,
        16 + 56 * 56 + 4,
        "3,156 bytes at the ceiling of 64"
    );
}

#[test]
fn a_bad_magic_crc_count_or_tag_is_no_tail() {
    let (bytes, r, _) = file(3, 0);
    let mut bad = bytes.clone();
    bad[0] ^= 1;
    assert!(Tail::decode(&bad, r.tag).is_none(), "magic");
    let mut bad = bytes.clone();
    bad[HEAD + 5] ^= 1;
    assert!(Tail::decode(&bad, r.tag).is_none(), "crc");
    let mut bad = bytes.clone();
    bad[11] = 4; // a count that the length does not give (the crc is wrong too: the count is under it)
    assert!(Tail::decode(&bad, r.tag).is_none(), "count");
    assert!(
        Tail::decode(&bytes, r.tag ^ 1).is_none(),
        "tag of another head"
    );
    // a count past the ceiling with a matching length and crc is refused too
    let paths: std::vec::Vec<_> = (0..TAIL_CEIL + 1).map(path).collect();
    let mut over = std::vec![0u8; Tail::bytes(TAIL_CEIL + 1)];
    let big = Tail::bytes(TAIL_CEIL + 1);
    over[0..4].copy_from_slice(&MAGIC.to_be_bytes());
    over[4..8].copy_from_slice(&VERSION.to_be_bytes());
    over[8..12].copy_from_slice(&((TAIL_CEIL + 1) as u32).to_be_bytes());
    for (k, p) in paths.iter().enumerate() {
        over[HEAD + k * SEL_PATH..HEAD + (k + 1) * SEL_PATH].copy_from_slice(p);
    }
    let crc = crc32(&over[..big - CRC]);
    over[big - CRC..].copy_from_slice(&crc.to_be_bytes());
    assert!(
        Tail::decode(&over, crc & 0x00ff_ffff).is_none(),
        "count over the ceiling"
    );
}

#[test]
fn a_cut_file_is_no_tail() {
    let (bytes, r, _) = file(5, 0);
    for cut in [0, 15, 16, bytes.len() / 2, bytes.len() - 1] {
        assert!(Tail::decode(&bytes[..cut], r.tag).is_none(), "cut at {cut}");
    }
    let mut longer = bytes.clone();
    longer.push(0);
    assert!(Tail::decode(&longer, r.tag).is_none(), "a trailing byte");
}

#[test]
fn a_path_without_a_nul_or_empty_is_no_tail() {
    let mut paths = std::vec![path(0), path(1)];
    paths[1] = [b'a'; SEL_PATH];
    let mut out = std::vec![0u8; Tail::bytes(2)];
    let r = Tail::encode(&paths, 0, &mut out);
    assert!(Tail::decode(&out, r.tag).is_none(), "no NUL");
    paths[1] = [0; SEL_PATH];
    let r = Tail::encode(&paths, 0, &mut out);
    assert!(Tail::decode(&out, r.tag).is_none(), "empty");
}

#[test]
fn the_head_names_its_tail_in_the_flags_and_keeps_the_safe_once_bit() {
    let (_, r, _) = file(2, 1);
    let head = Record::empty().with_tail(Some(r));
    assert_eq!(head.tail_ref(), Some(r));
    assert_eq!(head.flags & 0xff, sel::FLAG_TAIL | sel::FLAG_TAIL_SLOT);
    let mut safe = Record::empty();
    safe.flags = sel::FLAG_SAFE_ONCE;
    assert_eq!(
        safe.with_tail(Some(TailRef {
            slot: 0,
            tag: 0xabcdef
        }))
        .flags,
        1 | 4 | 0xabcdef00
    );
    assert_eq!(
        safe.with_tail(Some(r)).with_tail(None).flags,
        sel::FLAG_SAFE_ONCE
    );
    assert_eq!(Record::empty().tail_ref(), None);
}
