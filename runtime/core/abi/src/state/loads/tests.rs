use super::*;
use crate::plan::Verdict;
use crate::state::loads_len;

fn heads() -> [[u8; NAME_LEN]; SEL_V1_PATHS] {
    let mut h = [[0u8; NAME_LEN]; SEL_V1_PATHS];
    h[0][..5].copy_from_slice(b"a.dkm");
    h[1][..5].copy_from_slice(b"b.dkm");
    h
}

fn view<'a>(
    heads: &'a [[u8; NAME_LEN]; SEL_V1_PATHS],
    rows: [Option<&'a BootRow>; BOOT_ROWS],
    safe: bool,
    settled: bool,
) -> LoadsView<'a> {
    LoadsView {
        count: 3,
        safe,
        settled,
        rows,
        heads,
    }
}

#[test]
fn a_record_gives_its_row() {
    let heads = heads();
    let mut row = BootRow::SELECTED;
    row.planned(Verdict::Accepted);
    row.init();
    row.finished(OK);
    row.set_name(b"pluck.dkm");
    let mut rows = [None; BOOT_ROWS];
    rows[0] = Some(&row);
    // whatever the boot was
    for (safe, settled) in [(false, false), (true, false), (false, true)] {
        assert_eq!(view(&heads, rows, safe, settled).row(0), row);
    }
}

#[test]
fn no_record_in_a_safe_boot_is_skipped_with_the_selection_name() {
    let heads = heads();
    let row = view(&heads, [None; BOOT_ROWS], true, false).row(1);
    assert_eq!((row.state(), row.result()), (STATE_SKIPPED, E_SAFE_MODE));
    assert_eq!(&row.name()[..6], b"b.dkm\0");
}

#[test]
fn no_record_after_the_boot_loop_is_failed_for_want_of_memory() {
    let heads = heads();
    let row = view(&heads, [None; BOOT_ROWS], false, true).row(0);
    assert_eq!((row.state(), row.result()), (STATE_FAILED, E_NOMEM));
    assert_eq!(&row.name()[..6], b"a.dkm\0");
}

#[test]
fn no_record_before_that_is_selected() {
    let heads = heads();
    let row = view(&heads, [None; BOOT_ROWS], false, false).row(0);
    assert_eq!(
        (row.state(), row.result(), row.name()),
        (STATE_SELECTED, OK, &[0; NAME_LEN])
    );
}

#[test]
fn an_index_past_the_selection_is_selected_whatever_the_boot() {
    let heads = heads();
    let row = view(&heads, [None; BOOT_ROWS], true, true).row(3);
    assert_eq!(row, BootRow::SELECTED);
    assert_eq!(
        view(&heads, [None; BOOT_ROWS], false, true).row(BOOT_ROWS),
        BootRow::SELECTED
    );
}

#[test]
fn the_loads_reply_has_the_version_2_layout() {
    let heads = heads();
    let mut a = BootRow::SELECTED;
    a.planned(Verdict::Accepted);
    a.init();
    a.finished(OK);
    a.set_name(b"pluck.dk");
    let mut b = BootRow::SELECTED;
    b.planned(Verdict::Refused(crate::plan::Reason::DuplicateKey(
        0x0102_0304,
        0x0a0b_0c0d,
    )));
    b.set_result(E_PLAN_KEY);
    b.set_name(b"two");
    let mut c = BootRow::SELECTED;
    c.planned(Verdict::Accepted);
    c.init();
    c.finished(E_IMPORT);
    c.set_result(E_IMPORT);
    c.set_needs(b"usb-bulk\0\0\0\0");
    let mut rows = [None; BOOT_ROWS];
    rows[..3].copy_from_slice(&[Some(&a), Some(&b), Some(&c)]);
    let v = view(&heads, rows, false, false);
    let mut out = [0xeeu8; loads_len(SEL_V1_PATHS)];
    let n = loads_v2(&v, &mut out);
    assert_eq!(n, loads_len(3));
    assert_eq!(LOADS_ENTRY, 56);
    assert_eq!(out[..2], [2, 3]);
    let e1 = &out[2 + LOADS_ENTRY..2 + 2 * LOADS_ENTRY];
    assert_eq!(e1[..4], (E_PLAN_KEY as u32).to_be_bytes());
    assert_eq!(e1[4..8], [STATE_REFUSED, 0, 0, 0]);
    assert_eq!(e1[8..16], [1, 2, 3, 4, 0x0a, 0x0b, 0x0c, 0x0d]);
    assert_eq!(e1[16..28], [0; 12]);
    assert_eq!(&e1[28..31], b"two");
    assert_eq!(e1[31..56], [0; 25]);
    let e2 = &out[2 + 2 * LOADS_ENTRY..n];
    assert_eq!(e2[4], STATE_FAILED);
    assert_eq!(&e2[16..24], b"usb-bulk");
    assert_eq!(&out[2..6], &[0; 4], "OK is zero");
    // a v2 reply holds the first eight modules whatever the selection is
    let big = LoadsView {
        count: BOOT_ROWS,
        ..v
    };
    assert_eq!(loads_v2(&big, &mut out), loads_len(SEL_V1_PATHS));
    assert_eq!(out[1] as usize, SEL_V1_PATHS);
}

#[test]
fn the_reply_shows_a_row_without_a_record_by_the_rules() {
    let heads = heads();
    let mut a = BootRow::SELECTED;
    a.planned(Verdict::Accepted);
    a.init();
    a.finished(OK);
    let mut rows = [None; BOOT_ROWS];
    rows[0] = Some(&a);
    let v = view(&heads, rows, false, true);
    let mut out = [0u8; loads_len(SEL_V1_PATHS)];
    loads_v2(&v, &mut out);
    let e1 = &out[2 + LOADS_ENTRY..2 + 2 * LOADS_ENTRY];
    assert_eq!(e1[..4], (E_NOMEM as u32).to_be_bytes());
    assert_eq!(e1[4], STATE_FAILED);
    assert_eq!(&e1[28..34], b"b.dkm\0");
}

/// A selection of `n` modules, every one with a record whose name is `m<k>`.
fn rows_of(n: usize, store: &mut [BootRow]) -> [Option<&BootRow>; BOOT_ROWS] {
    let mut rows = [None; BOOT_ROWS];
    for (k, slot) in store.iter_mut().enumerate().take(n) {
        let mut r = BootRow::SELECTED;
        r.planned(Verdict::Accepted);
        r.init();
        r.finished(OK);
        r.set_name(std::format!("m{k}").as_bytes());
        *slot = r;
    }
    for (k, row) in store.iter().enumerate().take(n) {
        rows[k] = Some(row);
    }
    rows
}

#[test]
fn the_paged_reply_walks_a_selection_longer_than_eight_in_pages() {
    let heads = heads();
    let mut store = [BootRow::SELECTED; BOOT_ROWS];
    let rows = rows_of(BOOT_ROWS, &mut store);
    let v = LoadsView {
        count: 40,
        ..view(&heads, rows, false, false)
    };
    // room for 5 entries a page
    let mut out = [0u8; LOADS_PAGED_HEAD + 5 * LOADS_ENTRY];
    let mut seen = std::vec::Vec::new();
    let mut start = 0;
    loop {
        let n = loads_v3(&v, start, &mut out);
        assert_eq!(out[..2], [LOADS_PAGED_VERSION, 40]);
        assert_eq!(
            out[2] as usize,
            start.min(40),
            "the page names its first module"
        );
        let got = out[3] as usize;
        assert_eq!(n, LOADS_PAGED_HEAD + got * LOADS_ENTRY);
        if got == 0 {
            break;
        }
        for i in 0..got {
            let e = &out[LOADS_PAGED_HEAD + i * LOADS_ENTRY..][..LOADS_ENTRY];
            assert_eq!(e[4], STATE_ACTIVE);
            seen.push(std::string::String::from(
                std::string::String::from_utf8_lossy(&e[28..32]).trim_end_matches('\0'),
            ));
        }
        start += got;
    }
    let want: std::vec::Vec<_> = (0..40).map(|k| std::format!("m{k}")).collect();
    assert_eq!(
        seen, want,
        "every module once, in selection order, past the eighth"
    );
}

#[test]
fn the_paged_reply_holds_up_to_the_ceiling_and_nothing_past_the_end() {
    let heads = heads();
    let mut store = [BootRow::SELECTED; BOOT_ROWS];
    let rows = rows_of(BOOT_ROWS, &mut store);
    let v = LoadsView {
        count: BOOT_ROWS + 5,
        ..view(&heads, rows, false, false)
    };
    let mut out = [0u8; LOADS_PAGED_HEAD + 15 * LOADS_ENTRY];
    loads_v3(&v, 0, &mut out);
    assert_eq!(
        out[1] as usize, BOOT_ROWS,
        "a count above the rows is cut to them"
    );
    assert_eq!(out[3], 15, "the page is as long as the room");
    let n = loads_v3(&v, BOOT_ROWS + 9, &mut out);
    assert_eq!(
        (n, out[2] as usize, out[3]),
        (LOADS_PAGED_HEAD, BOOT_ROWS, 0)
    );
}

#[test]
fn a_row_past_the_head_record_has_no_name_but_the_rule_still_applies() {
    let heads = heads();
    let v = LoadsView {
        count: BOOT_ROWS,
        ..view(&heads, [None; BOOT_ROWS], false, true)
    };
    let row = v.row(SEL_V1_PATHS + 2);
    assert_eq!((row.state(), row.result()), (STATE_FAILED, E_NOMEM));
    assert_eq!(row.name(), &[0; NAME_LEN]);
    let safe = LoadsView {
        safe: true,
        settled: false,
        ..v
    };
    assert_eq!(safe.row(SEL_V1_PATHS + 2).state(), STATE_SKIPPED);
}
