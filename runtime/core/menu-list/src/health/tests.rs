use super::*;

fn health(flags: u32) -> DkrtHealth {
    // SAFETY: the struct is plain integers
    let mut h: DkrtHealth = unsafe { core::mem::zeroed() };
    h.flags = flags | HEALTH_MODULE;
    h
}

extern crate std;
use std::{format, string::String, vec::Vec};

fn page(h: &DkrtHealth) -> Vec<String> {
    let mut r = Row::BLANK;
    let n = row(h, usize::MAX, &mut r);
    (0..n)
        .map(|i| {
            row(h, i, &mut r);
            r
        })
        .map(|r| match r.bar() {
            Some((level, max)) => format!("{}|{}|{level}/{max}", r.label(), r.value()),
            None => format!("{}|{}", r.label(), r.value()),
        })
        .collect()
}

#[test]
fn unknown_figures_read_dashes_and_have_no_bar() {
    assert_eq!(
        page(&health(0)),
        [
            "CPU REL|--",
            "DSP LOAD|--",
            "DSP MAX|--",
            "CPU FREE|0 KB",
            "DSP FREE|--",
            "CARD|--",
            "STORE USED|--",
            "STORE FREE|--",
        ]
    );
}

#[test]
fn loads_round_to_a_percent_and_stop_at_the_whole() {
    let mut h = health(HEALTH_CPU | HEALTH_DSP);
    (h.cpu_x10, h.dsp_avg_x10, h.dsp_max_x10) = (4, 995, 1200);
    assert_eq!(
        page(&h)[..3],
        [
            "CPU REL|0%|4/1000",
            "DSP LOAD|100%|995/1000",
            "DSP MAX|120%|1000/1000",
        ]
    );
}

#[test]
fn sizes_the_largest_blocks_and_the_store() {
    let mut h = health(HEALTH_STORE);
    h.arena_free = 2 * 1024 * 1024 + 300 * 1024;
    h.arena_largest = 511 * 1024;
    (h.dsp_area_total, h.dsp_area_free, h.dsp_area_largest) = (100, 96 * 1024, 96 * 1024);
    h.card_sectors = 62_333_952;
    (h.store_used, h.store_free) = (812, 22_963_000);
    assert_eq!(
        page(&h)[3..],
        [
            "CPU FREE|2.2 MB",
            "CPU BIG|511 KB",
            "DSP FREE|96 KB",
            "CARD|31.9 GB",
            "STORE USED|812 KB",
            "STORE FREE|21.8 GB",
        ]
    );
}

#[test]
fn a_device_without_a_dsp_has_no_dsp_row_and_says_what_is_wrong() {
    let mut h = health(HEALTH_NO_DSP | HEALTH_HEAP_BAD | HEALTH_HEAP_CUT);
    h.flags &= !HEALTH_MODULE;
    assert_eq!(
        page(&h),
        [
            "CPU REL|--",
            "MEM|BAD CUT",
            "CPU FREE|0 KB",
            "CARD|--",
            "STORE USED|--",
            "STORE FREE|--",
            "NO HEALTH MODULE|",
        ]
    );
}
