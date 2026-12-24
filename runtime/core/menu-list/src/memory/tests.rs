use super::*;
use dkrt_sdk::proto::{CORE_POOLS, CORE_POOL_ARENA, CORE_POOL_DSP_AREA, CORE_POOL_HEAP};

extern crate std;
use std::{format, string::String, vec::Vec};

fn pool(index: usize, used: u32, limit: u32, label: &[u8; 4]) -> DkrtPool {
    // SAFETY: the struct is plain integers
    let mut p: DkrtPool = unsafe { core::mem::zeroed() };
    (p.owner, p.name) = (dkheader::name_hash("core"), CORE_POOLS[index].0);
    (p.used, p.limit, p.label) = (used, limit, *label);
    p
}

fn page(pools: &[DkrtPool], arena_free: u32) -> Vec<String> {
    let mut r = Row::BLANK;
    let n = row(pools, arena_free, usize::MAX, &mut r);
    (0..n)
        .map(|i| {
            row(pools, arena_free, i, &mut r);
            r
        })
        .map(|r| match r.bar() {
            Some((level, max)) => format!("{}|{}|{level}/{max}", r.label(), r.value()),
            None => format!("{}|{}", r.label(), r.value()),
        })
        .collect()
}

#[test]
fn shares_counts_and_the_internal_table() {
    let mut internal = pool(CORE_POOL_ARENA, 12, 128, b"MODS");
    internal.limit_kind = LIMIT_INTERNAL;
    let mut count = pool(CORE_POOL_ARENA, 3, 8, b"MACH");
    count.owner = 1;
    let pools = [
        pool(CORE_POOL_ARENA, 1, 4, b"CPU "),
        pool(CORE_POOL_DSP_AREA, 9, 4, b"DSP\0"),
        pool(CORE_POOL_HEAP, 0, u32::MAX, b"RAM "),
        count,
        internal,
    ];
    assert_eq!(
        page(&pools, 512 * 1024),
        [
            "CPU|25%|1/4",
            "DSP|100%|4/4",
            "RAM|0%|0/4294967295",
            "MACH|3/8|3/8",
            "MODS|12",
            "FREE|512 K",
        ]
    );
}

#[test]
fn a_pool_without_a_label_or_a_limit_has_no_row() {
    let pools = [
        pool(CORE_POOL_ARENA, 1, 4, b"\0\0\0\0"),
        pool(CORE_POOL_ARENA, 1, 0, b"RAM "),
    ];
    assert!(page(&pools, 0).is_empty());
}

/// The number is written once, in C.
#[test]
fn the_internal_limit_is_the_one_of_the_header() {
    let header = include_str!("../../../include/dkrt.h");
    let line = header
        .lines()
        .find(|l| l.starts_with("#define DKRT_LIMIT_INTERNAL "))
        .unwrap();
    assert_eq!(line.split(' ').nth(2), Some("4"));
    assert_eq!(LIMIT_INTERNAL, 4);
}
