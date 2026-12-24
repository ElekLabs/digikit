use super::*;

extern crate std;
use std::{format, string::String, string::ToString, vec::Vec};

fn diag() -> DkrtDiag {
    // SAFETY: the struct is plain integers and bytes
    unsafe { core::mem::zeroed() }
}

/// Every row as `label value` (a problem is its text alone).
fn lines(f: &AboutFacts) -> Vec<String> {
    let mut r = Row::BLANK;
    let n = row(f, usize::MAX, &mut r);
    (0..n)
        .map(|i| {
            row(f, i, &mut r);
            match r.value() {
                "" => r.label().to_string(),
                v => format!("{} {v}", r.label()),
            }
        })
        .collect()
}

fn none(_: usize, _: &mut RowText<NAME_BYTES>, _: &mut RowText<RESULT_BYTES>) -> bool {
    false
}

fn facts(diag: &DkrtDiag) -> AboutFacts<'_> {
    AboutFacts {
        version: "V",
        runtime: 0x0001_0203,
        boot_loaded: 2,
        boot_count: 3,
        modules_loaded: 2,
        free: 412 * 1024 + 5,
        safe: "",
        selection_error: false,
        diag,
        unlisted_count: 0,
        unlisted: &none,
    }
}

#[test]
fn a_healthy_boot_has_the_six_rows() {
    let d = diag();
    assert_eq!(
        lines(&facts(&d)),
        [
            "DIGIKIT V",
            "RUNTIME 1.2.3",
            "BOOT 2 OF 3 OK",
            "MODULES 2 LOADED",
            "FREE 412 KB",
        ]
    );
}

#[test]
fn every_problem_comes_first_in_its_order() {
    let mut d = diag();
    d.card_state = CARD_FOREIGN;
    d.card_first_nonblank = 7;
    d.dsp_stopped = 1;
    d.dsp_crumb = 4 | 2 << 8 | 9 << 16;
    d.fault_rows = 9; // more than the table holds: the table's rows only
    for row in &mut d.fault_text {
        row[..2].copy_from_slice(b"IN");
    }
    let gone = |k: usize, name: &mut RowText<NAME_BYTES>, result: &mut RowText<RESULT_BYTES>| {
        name.out().put("GONE");
        result.out().put("- NEEDS X");
        k == 0
    };
    let mut f = facts(&d);
    (f.safe, f.selection_error, f.unlisted_count, f.unlisted) = ("KEY HELD", true, 1, &gone);
    assert_eq!(
        lines(&f)[..12],
        [
            "SAFE: KEY HELD",
            "CARD READ-ONLY",
            "NOT OURS AT 7",
            "NO BOOT COUNTER",
            "DSP STOPPED",
            "LAST: CALL V2 T9",
            "IN",
            "IN",
            "IN",
            "IN",
            "SELECTION READ ERROR",
            "GONE - NEEDS X",
        ]
    );
}

#[test]
fn an_unreadable_card_says_so_and_no_crumb_has_no_line() {
    let mut d = diag();
    d.card_state = CARD_UNREADABLE;
    d.dsp_stopped = 1;
    assert_eq!(
        lines(&facts(&d))[..4],
        [
            "CARD READ-ONLY",
            "CARD UNREADABLE",
            "NO BOOT COUNTER",
            "DSP STOPPED"
        ]
    );
}

#[test]
fn a_row_builds_the_words_of_one_boot_module_at_most() {
    let d = diag();
    let asked = core::cell::Cell::new(0);
    let gone = |k: usize, name: &mut RowText<NAME_BYTES>, _: &mut RowText<RESULT_BYTES>| {
        asked.set(asked.get() + 1);
        name.out().put("GONE");
        k < 40
    };
    let mut f = facts(&d);
    (f.unlisted_count, f.unlisted) = (40, &gone);
    let mut r = Row::BLANK;
    for i in 0..45 {
        asked.set(0);
        assert_eq!(row(&f, i, &mut r), 45);
        assert_eq!(asked.get(), u32::from(i < 40), "row {i}");
    }
}
