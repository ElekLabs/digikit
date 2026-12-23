use super::*;

fn pad(s: &[u8]) -> [u8; 16] {
    let mut n = [0u8; 16];
    n[..s.len()].copy_from_slice(s);
    n
}

#[test]
fn a_name_keeps_the_stock_table_and_pads_go() {
    assert_eq!(
        file_path(12, &pad(b"MY SONG")).as_bytes(),
        b"projects/013-MY SONG.dkp"
    );
    assert_eq!(
        file_path(0, &pad(b"A-Z 09~!@#$%^&)")).as_bytes(),
        b"projects/001-A-Z 09~!@#$%^&).dkp"
    );
    // spaces and zeros at the end are padding
    let mut n = pad(b"X ");
    n[2] = 0;
    assert_eq!(file_path(127, &n).as_bytes(), b"projects/128-X.dkp");
}

#[test]
fn bytes_a_path_cannot_hold_become_underscores_and_an_empty_name_is_valid() {
    // the stock letters Ä Ö Ü are bytes of 0xc4 and up; a zero inside the name; a slash
    let mut n = pad(b"A");
    n[1] = 0xc4;
    n[2] = 0;
    n[3] = b'/';
    n[4] = b'B';
    assert_eq!(file_path(5, &n).as_bytes(), b"projects/006-A___B.dkp");
    assert_eq!(file_path(12, &[0u8; 16]).as_bytes(), b"projects/013-.dkp");
    assert_eq!(file_path(12, &[b' '; 16]).as_bytes(), b"projects/013-.dkp");
}

#[test]
fn the_longest_path_fits_a_store_path() {
    let full = file_path(127, &[b'W'; 16]);
    assert_eq!(full.n, 9 + 3 + 1 + 16 + 4);
    let a = archive_path(&[b'W'; 16], 0xdead_beef);
    assert_eq!(
        a.as_bytes(),
        b"projects/archive/WWWWWWWWWWWWWWWW-deadbeef.dkp"
    );
    assert!(a.n <= PATH_MAX);
    assert!(full
        .as_bytes()
        .iter()
        .chain(a.as_bytes())
        .all(|&c| (0x20..=0x7e).contains(&c)));
}

#[test]
fn a_numbered_archive_copy_adds_a_suffix_and_the_longest_still_fits() {
    let name = [b'W'; 16];
    assert_eq!(
        archive_path_copy(&name, 0xdead_beef, 1).as_bytes(),
        archive_path(&name, 0xdead_beef).as_bytes()
    );
    assert_eq!(
        archive_path_copy(&name, 0xdead_beef, 2).as_bytes(),
        b"projects/archive/WWWWWWWWWWWWWWWW-deadbeef-2.dkp"
    );
    assert_eq!(archive_path_copy(&name, 1, ARCHIVE_COPIES_MAX).n, PATH_MAX);
}

#[test]
fn the_file_number_is_the_menu_number_of_the_slot() {
    assert_eq!(file_path(0, &pad(b"X")).as_bytes(), b"projects/001-X.dkp");
    assert_eq!(file_path(127, &pad(b"X")).as_bytes(), b"projects/128-X.dkp");
    assert_eq!(slot_of(b"projects/001-X.dkp"), Some(0));
    assert_eq!(slot_of(b"projects/128-X.dkp"), Some(127));
    assert_eq!(slot_of(b"projects/000-x.dkp"), None);
    assert_eq!(slot_of(b"projects/129-x.dkp"), None);
}

fn slot_of(row: &[u8]) -> Option<u32> {
    parse_row(row).map(|row| row.slot)
}

#[test]
fn a_listing_row_names_its_slot_only_when_it_has_the_shape() {
    assert_eq!(slot_of(b"projects/013-MY SONG.dkp"), Some(12));
    assert_eq!(slot_of(b"projects/128-.dkp"), Some(127));
    assert_eq!(
        parse_row(b"projects/013-MY SONG.dkp").unwrap().name,
        b"MY SONG"
    );
    for bad in [
        &b"projects/archive"[..],
        b"projects/000-X.dkp",
        b"projects/129-X.dkp",
        b"projects/12-X.dkp",
        b"projects/012_X.dkp",
        b"projects/012-X.dk",
        b"modules/012-X.dkp",
        b"projects/0a2-X.dkp",
        b"projects/012c-X.dkp",
        b"projects/012b.dkp",
    ] {
        assert_eq!(slot_of(bad), None, "{:?}", core::str::from_utf8(bad));
    }
}

#[test]
fn the_mark_of_a_bridge_is_after_the_slot_number_so_no_project_name_makes_one() {
    let bridge = bridge_path(12, &pad(b"SONG"));
    assert_eq!(bridge.as_bytes(), b"projects/013b-SONG.dkp");
    let row = parse_row(bridge.as_bytes()).unwrap();
    assert_eq!(
        (row.slot, row.kind, row.name),
        (12, FileKind::Bridge, &b"SONG"[..])
    );
    // names with a dot or a `b` in them are normal files
    for name in [&b"SONG.b"[..], b"IMAGINARY.T", b"b", b"X.b.dkp"] {
        let file = file_path(12, &pad(name));
        assert_eq!(parse_row(file.as_bytes()).unwrap().kind, FileKind::Normal);
        assert!(!is_bridge(file.as_bytes()));
    }
}
