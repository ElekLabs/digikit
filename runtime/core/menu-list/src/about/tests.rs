use super::*;

extern crate std;
use std::{string::String, string::ToString, vec::Vec};

fn diag() -> DkrtDiag {
    // SAFETY: the struct is plain integers and bytes
    unsafe { core::mem::zeroed() }
}

fn lines(f: &AboutFacts) -> Vec<String> {
    let mut page = AboutPage::EMPTY;
    rows(f, &mut page);
    let mut line = RowText::EMPTY;
    let mut all = Vec::new();
    while page.line(all.len(), &mut line) {
        all.push(line.as_str().to_string());
    }
    all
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
        unlisted: &[],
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
            "BOOT: 2 OF 3 OK",
            "MODULES 2 LOADED",
            "FREE 412 KB",
            "RAM KEPT: NO",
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
    let mut gone = Unlisted {
        name: RowText::EMPTY,
        result: RowText::EMPTY,
    };
    gone.name.put("GONE");
    gone.result.put("- NEEDS X");
    let gone = [gone];
    let mut f = facts(&d);
    (f.safe, f.selection_error, f.unlisted) = ("KEY HELD", true, &gone);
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
