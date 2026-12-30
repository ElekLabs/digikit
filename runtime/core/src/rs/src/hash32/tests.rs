use super::*;

#[test]
fn the_slot_is_odd_big_endian_with_28_zeros() {
    let s = slot(0x1234_5678);
    assert_eq!(&s[..4], &[0x12, 0x34, 0x56, 0x79]);
    assert!(s[4..].iter().all(|&b| b == 0));
    assert_eq!(slot(0)[3], 1);
}

fn streamed(data: &[u8], cuts: &[usize]) -> u32 {
    let mut h = Hash32::new();
    let mut at = 0;
    for &c in cuts {
        let c = c.min(data.len());
        if c > at {
            unsafe { h.update(data.as_ptr().add(at), (c - at) as u32) };
            at = c;
        }
    }
    unsafe { h.update(data.as_ptr().add(at), (data.len() - at) as u32) };
    h.finish()
}

fn data(n: usize) -> Vec<u8> {
    let mut x = 0x1234_5678u32;
    (0..n)
        .map(|_| {
            x = x.wrapping_mul(1664525).wrapping_add(1013904223);
            (x >> 24) as u8
        })
        .collect()
}

/// `dksample::content_hash` of `data(n)` for each `n` (made with that function; the build copies this crate away from the repository, so it is not a dev-dependency).
const VECTORS: &[(usize, u32)] = &[
    (0, 0x43fa243a),
    (1, 0x311f39cd),
    (2, 0x77595199),
    (3, 0x03d9d7d1),
    (4, 0x7f281151),
    (5, 0xa3e56e75),
    (6, 0x71796fa3),
    (7, 0x588949ce),
    (8, 0x3852e194),
    (9, 0x0a455d5c),
    (10, 0xb984e26f),
    (11, 0x7d07884b),
    (12, 0xe5b56d51),
    (13, 0x5a4ab629),
    (14, 0xd4279301),
    (15, 0x61d6284a),
    (16, 0x6588bbe8),
    (17, 0xb48a02fd),
    (18, 0x77959f01),
    (19, 0xc51ba03f),
    (20, 0xd1ffcd8c),
    (21, 0x2cc5399b),
    (22, 0x31b7e3f9),
    (23, 0xc18abefb),
    (24, 0x70004baf),
    (25, 0xe4ceea92),
    (26, 0x525999ff),
    (27, 0xae0a244d),
    (28, 0xcf7f782c),
    (29, 0x1539f78f),
    (30, 0x8405a788),
    (31, 0xc7411916),
    (32, 0x1e9bdbe9),
    (33, 0x88f160c0),
    (34, 0xdd6e0cd9),
    (35, 0xa6b8a886),
    (36, 0xe3505824),
    (37, 0xe340f9c3),
    (38, 0x044da797),
    (39, 0xd3ba48c2),
    (40, 0x591738c3),
    (41, 0xddd431d1),
    (42, 0x84098d5b),
    (43, 0x45906b48),
    (44, 0x991c8d3c),
    (45, 0x5f548cab),
    (46, 0xa31b74c6),
    (47, 0x86efe3c4),
    (48, 0xeeb5794e),
    (49, 0x74d6d286),
    (50, 0x7dfd63d1),
    (51, 0x04db010b),
    (52, 0xbfd0217e),
    (53, 0x1a10d7fb),
    (54, 0xede3843a),
    (55, 0xe1cf7b98),
    (56, 0x626d05c9),
    (57, 0x4e9878c2),
    (58, 0xa662a285),
    (59, 0xdcfdab54),
    (60, 0xfcb37467),
    (61, 0x4d471aca),
    (62, 0x562ae34d),
    (63, 0x9b743c63),
    (64, 0x41889f09),
    (511, 0x47f0a4ee),
    (512, 0xeda1aabd),
    (513, 0x07cd58c1),
    (4096, 0x9ceb7465),
    (32775, 0x1de5ed8a),
];

#[test]
fn whole_matches_dksample() {
    for &(n, want) in VECTORS {
        assert_eq!(streamed(&data(n), &[]), want, "len {n}");
    }
}

#[test]
fn any_split_matches_dksample() {
    let mut x = 99u32;
    let mut rnd = |m: usize| {
        x = x.wrapping_mul(1664525).wrapping_add(1013904223);
        (x >> 8) as usize % m
    };
    for &(n, want) in VECTORS {
        let d = data(n);
        for _ in 0..40 {
            let k = rnd(8);
            let mut cuts: Vec<usize> = (0..k).map(|_| rnd(n + 1)).collect();
            cuts.sort();
            assert_eq!(streamed(&d, &cuts), want, "len {n} cuts {cuts:?}");
        }
        // chunks as DATA sends them: multiples of 512, the last one short
        let cuts: Vec<usize> = (1..).map(|i| i * 512).take_while(|&c| c < n).collect();
        assert_eq!(streamed(&d, &cuts), want, "len {n} 512-chunks");
    }
}

/// The textbook byte-wise lookup3 (seed in all three words, big-endian words, the last 1 to 12 bytes as the tail), kept apart from the chain
/// form of `mix` and from the word loads of `update`.
fn reference(d: &[u8]) -> u32 {
    let r = |x: u32, k: u32| x.rotate_left(k);
    let w = |s: &[u8]| s.iter().enumerate().fold(0u32, |acc, (i, &b)| acc | (b as u32) << (24 - 8 * i as u32));
    let (mut a, mut b, mut c) = (SEED, SEED, SEED);
    if d.is_empty() {
        return c;
    }
    let mut rest = d;
    while rest.len() > 12 {
        a = a.wrapping_add(w(&rest[0..4]));
        b = b.wrapping_add(w(&rest[4..8]));
        c = c.wrapping_add(w(&rest[8..12]));
        a = a.wrapping_sub(c); a ^= r(c, 4); c = c.wrapping_add(b);
        b = b.wrapping_sub(a); b ^= r(a, 6); a = a.wrapping_add(c);
        c = c.wrapping_sub(b); c ^= r(b, 8); b = b.wrapping_add(a);
        a = a.wrapping_sub(c); a ^= r(c, 16); c = c.wrapping_add(b);
        b = b.wrapping_sub(a); b ^= r(a, 19); a = a.wrapping_add(c);
        c = c.wrapping_sub(b); c ^= r(b, 4); b = b.wrapping_add(a);
        rest = &rest[12..];
    }
    let m = rest.len();
    a = a.wrapping_add(w(&rest[..m.min(4)]));
    if m > 4 {
        b = b.wrapping_add(w(&rest[4..m.min(8)]));
    }
    if m > 8 {
        c = c.wrapping_add(w(&rest[8..]));
    }
    c ^= b; c = c.wrapping_sub(r(b, 14));
    a ^= c; a = a.wrapping_sub(r(c, 11));
    b ^= a; b = b.wrapping_sub(r(a, 25));
    c ^= b; c = c.wrapping_sub(r(b, 16));
    a ^= c; a = a.wrapping_sub(r(c, 4));
    b ^= a; b = b.wrapping_sub(r(a, 14));
    c ^= b; c.wrapping_sub(r(b, 24))
}

#[test]
fn random_lengths_pieces_and_alignments_match_the_reference() {
    let mut x = 0xc0ff_ee11u32;
    let mut rnd = |m: usize| {
        x = x.wrapping_mul(1664525).wrapping_add(1013904223);
        (x >> 8) as usize % m
    };
    for round in 0..3000 {
        let n = if round % 10 == 0 { rnd(40000) } else { rnd(300) };
        let skew = rnd(4); // the data starts at a 4-byte aligned address plus `skew`
        let mut backing = vec![0u32; (n + skew) / 4 + 2];
        let bytes = unsafe { core::slice::from_raw_parts_mut(backing.as_mut_ptr() as *mut u8, backing.len() * 4) };
        for b in bytes.iter_mut() {
            *b = rnd(256) as u8;
        }
        let d = &bytes[skew..skew + n];
        let want = reference(d);
        let mut h = Hash32::new();
        let mut at = 0;
        while at < n {
            // piece sizes: 1 byte to a block or two, sometimes thousands
            let m = match rnd(4) {
                0 => 1 + rnd(13),
                1 => 1 + rnd(40),
                2 => 512 * (1 + rnd(4)),
                _ => 1 + rnd(5000),
            };
            let m = m.min(n - at);
            unsafe { h.update(d.as_ptr().add(at), m as u32) };
            at += m;
        }
        assert_eq!(h.finish(), want, "len {n} skew {skew} round {round}");
    }
}
