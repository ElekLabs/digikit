//! The rows of the HEALTH page: which figures of `dkrt_health` there are, their order, their words and which have a bar (a load is a share of its whole; a size or a count is a number).

use crate::row::{Picker, Row};
use crate::TextOut;
use dkrt_sdk::{
    DkrtHealth, HEALTH_CPU, HEALTH_DSP, HEALTH_HEAP_BAD, HEALTH_HEAP_CUT, HEALTH_MEMORY_DAMAGED,
    HEALTH_MODULE, HEALTH_NO_DSP, HEALTH_STORE,
};

#[cfg(test)]
mod tests;

/// The block header of the arena: `arena_largest` is a payload, `arena_free` sums block sizes.
const ARENA_HEADER: u32 = 16;

/// A load in tenths of a percent.
const LOAD_MAX: u32 = 1000;

/// `n` bytes as `12.3 MB` or, below a megabyte, `511 KB`.
fn size(t: &mut TextOut, n: u32) {
    if n >= 1024 * 1024 {
        t.tenths((n / 1024 * 10) / 1024).put(" MB");
    } else {
        t.number(n / 1024).put(" KB");
    }
}

/// A size in KiB as `812 KB`, `12.3 MB` or `21.9 GB` (a store can be 22 GiB).
fn size_kb(t: &mut TextOut, kb: u32) {
    if kb >= 1024 * 1024 {
        t.tenths((kb / 1024 * 10) / 1024).put(" GB");
    } else if kb >= 1024 {
        t.tenths((kb * 10) / 1024).put(" MB");
    } else {
        t.number(kb).put(" KB");
    }
}

fn load(g: &mut Picker, label: &[u8], known: bool, x10: u32) {
    if let Some(row) = g.row(label) {
        if known {
            row.value.out().number((x10 + 5) / 10).put("%");
            (row.level, row.max) = (x10.min(LOAD_MAX), LOAD_MAX);
        } else {
            row.value.out().put("--");
        }
    }
}

/// Row `i` of the page of `h` into `out`; returns the rows the page has.
pub fn row(h: &DkrtHealth, i: usize, out: &mut Row) -> usize {
    let has = |flag: u32| h.flags & flag != 0;
    let dsp = !has(HEALTH_NO_DSP);
    let mut g = Picker::new(i, out);
    // relative to the quietest window since boot, not to the CPU's capacity
    load(&mut g, b"CPU REL", has(HEALTH_CPU), h.cpu_x10);
    if dsp {
        load(&mut g, b"DSP LOAD", has(HEALTH_DSP), h.dsp_avg_x10);
        load(&mut g, b"DSP MAX", has(HEALTH_DSP), h.dsp_max_x10);
    }
    // the heap's figures are the MEMORY page's RAM row; here only what is wrong with it or with the runtime's memory
    if has(HEALTH_HEAP_BAD | HEALTH_MEMORY_DAMAGED | HEALTH_HEAP_CUT) {
        if let Some(row) = g.row(b"MEM") {
            let mut t = row.value.out();
            let mut gap = "";
            for (flag, word) in [
                (HEALTH_HEAP_BAD, "BAD"),
                (HEALTH_MEMORY_DAMAGED, "DMG"),
                (HEALTH_HEAP_CUT, "CUT"),
            ] {
                if has(flag) {
                    t.put(gap).put(word);
                    gap = " ";
                }
            }
        }
    }
    if let Some(row) = g.row(b"CPU FREE") {
        size(&mut row.value.out(), h.arena_free);
    }
    if h.arena_largest.saturating_add(ARENA_HEADER) < h.arena_free {
        if let Some(row) = g.row(b"CPU BIG") {
            size(&mut row.value.out(), h.arena_largest);
        }
    }
    if dsp {
        if let Some(row) = g.row(b"DSP FREE") {
            if h.dsp_area_total != 0 {
                size(&mut row.value.out(), h.dsp_area_free);
            } else {
                row.value.out().put("--");
            }
        }
        if h.dsp_area_total != 0 && h.dsp_area_largest < h.dsp_area_free {
            if let Some(row) = g.row(b"DSP BIG") {
                size(&mut row.value.out(), h.dsp_area_largest);
            }
        }
    }
    // the card's capacity in GB of 10^9 bytes with one decimal (sectors * 512 / 10^8 tenths, within 0.001 %)
    if let Some(row) = g.row(b"CARD") {
        if h.card_sectors == u32::MAX || h.card_sectors == 0 {
            row.value.out().put("--");
        } else {
            row.value.out().tenths(h.card_sectors / 195_312).put(" GB");
        }
    }
    for (label, kb) in [
        (&b"STORE USED"[..], h.store_used),
        (&b"STORE FREE"[..], h.store_free),
    ] {
        if let Some(row) = g.row(label) {
            if has(HEALTH_STORE) {
                size_kb(&mut row.value.out(), kb);
            } else {
                row.value.out().put("--");
            }
        }
    }
    if !has(HEALTH_MODULE) {
        g.row(b"NO HEALTH MODULE");
    }
    g.count()
}
