use super::*;
use crate::plan::Verdict;
use crate::state::loads_len;

fn heads() -> [[u8; NAME_LEN]; BOOT_ROWS] {
    let mut h = [[0u8; NAME_LEN]; BOOT_ROWS];
    h[0][..5].copy_from_slice(b"a.dkm");
    h[1][..5].copy_from_slice(b"b.dkm");
    h
}

fn view<'a>(
    heads: &'a [[u8; NAME_LEN]; BOOT_ROWS],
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
    let rows = [Some(&a), Some(&b), Some(&c), None, None, None, None, None];
    let v = view(&heads, rows, false, false);
    let mut out = [0xeeu8; loads_len(BOOT_ROWS)];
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
    // a count above the table is cut to the table
    let big = LoadsView {
        count: BOOT_ROWS + 3,
        ..v
    };
    assert_eq!(loads_v2(&big, &mut out), loads_len(BOOT_ROWS));
    assert_eq!(out[1] as usize, BOOT_ROWS);
}

#[test]
fn the_reply_shows_a_row_without_a_record_by_the_rules() {
    let heads = heads();
    let mut a = BootRow::SELECTED;
    a.planned(Verdict::Accepted);
    a.init();
    a.finished(OK);
    let rows = [Some(&a), None, None, None, None, None, None, None];
    let v = view(&heads, rows, false, true);
    let mut out = [0u8; loads_len(BOOT_ROWS)];
    loads_v2(&v, &mut out);
    let e1 = &out[2 + LOADS_ENTRY..2 + 2 * LOADS_ENTRY];
    assert_eq!(e1[..4], (E_NOMEM as u32).to_be_bytes());
    assert_eq!(e1[4], STATE_FAILED);
    assert_eq!(&e1[28..34], b"b.dkm\0");
}
