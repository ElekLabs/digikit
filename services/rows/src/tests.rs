use super::*;
use dkrt_test_support::address_map::AddressMap;

#[test]
fn a_firmware_string_holds_length_capacity_refcount_and_the_characters() {
    let mut rep = [0xaau8; 64];
    let map = AddressMap::new();
    let at = DevAddr::new(map.place(rep.as_mut_ptr(), 64));
    let _space = map.install();
    let chars = unsafe { make_rep(rep.as_mut_ptr(), b"Name\0".as_ptr(), false) };
    assert_eq!(chars, at.get() + 12, "the address of the characters");
    assert_eq!(rep[..12], [0, 0, 0, 4, 0, 0, 0, 4, 0xff, 0xff, 0xff, 0xff]);
    assert_eq!(&rep[12..17], b"Name\0");
    let mut up = [0u8; 64];
    map.place(up.as_mut_ptr(), 64);
    unsafe { make_rep(up.as_mut_ptr(), b"Name 2\0".as_ptr(), true) };
    assert_eq!(&up[12..19], b"NAME 2\0");
}

#[test]
fn a_stock_row_of_the_copy_takes_a_range_and_gives_back_the_old_one() {
    use dkrt_test_support::FakeCore;
    // the stock table at 0x1000 (60-byte rows), its copy at 0x8000; registry rows from code 100 on
    let mut core = FakeCore::new();
    let mut t = std::vec![0u32; 90];
    t[w::P_TABLE] = 0x8000;
    t[w::PF_SIZE] = 60;
    t[w::P_FIRST] = 100;
    core.set_rows_info(t);
    let inf = unsafe { rows_info(&core) };
    let row = |code: u32| 0x1000 + 60 * code;
    unsafe {
        core.wr(0x8000 + 60 * 79 + 8, 0);
        core.wr(0x8000 + 60 * 79 + 12, 0x600);
        let prev = set_stock_range(&core, inf, 0x1000, row(79), 0, 0xe00);
        assert_eq!(prev, Some((0, 0x600)), "the pair that was there");
        assert_eq!(core.rd(0x8000 + 60 * 79 + 12), 0xe00, "the copy changed");
        assert_eq!(core.rd(row(79) + 12), 0, "the stock address is not written");
        // the pair goes back
        assert_eq!(
            set_stock_range(&core, inf, 0x1000, row(79), 0, 0x600),
            Some((0, 0xe00))
        );
        assert_eq!(core.rd(0x8000 + 60 * 79 + 12), 0x600);
    }
}

/// A peer-CPU device's row has 13 words; a registry of `core/rows` in `rows_info` gives the row 7 more, behind them.
#[test]
fn a_short_parameter_row_has_only_the_words_its_device_has_and_the_registry_row_follows() {
    use dkrt_test_support::FakeCore;
    let mut core = FakeCore::new();
    let mut t = std::vec![0u32; w::WORDS];
    t[w::P_TABLE] = 0x8000;
    t[w::PF_SIZE] = 52;
    t[w::P_FIRST] = 1;
    t[w::SPEC + 1] = 0x108;
    t[w::SPEC + 12] = 0x104;
    core.set_rows_info(t.clone());
    let inf = unsafe { rows_info(&core) };
    unsafe {
        let row = lower_param_row(&core, inf, 0, 37, 0, 0xf00, 0x500, 0x9100, 0x9120);
        assert_eq!(row.bytes().len(), 52, "the stride of the device's row");
        assert_eq!(row.word(1), 37);
        assert_eq!(row.word(12), 0x9120);
        assert_eq!(row.word(13), 0, "no word past the row");
        // the lowering writes nothing: the owner of the table does
        assert!(core.mem.borrow().is_empty());
    }
    // with the registry: name, short, then the template, slot and range from the template offset on (28 bytes)
    t[w::P_ROWS] = 0x9000;
    t[w::P_ROW_SIZE] = 28;
    t[w::P_TEMPLATE_OFF] = 8;
    core.set_rows_info(t);
    let inf = unsafe { rows_info(&core) };
    unsafe {
        let row = lower_param_row(&core, inf, 0, 37, 0, 0xf00, 0x500, 0x9100, 0x9120);
        assert_eq!(row.bytes().len(), 52 + 28);
        assert_eq!(row.word(12), 0x9120, "the table row is as before");
        assert_eq!(
            [13, 14, 15, 16, 17, 18, 19].map(|i| row.word(i)),
            [0x9100, 0x9120, 0, 37, 0, 0xf00, 0x500]
        );
    }
}

#[test]
fn a_row_that_is_not_stock_and_a_missing_table_are_refused_without_a_write() {
    use dkrt_test_support::FakeCore;
    let mut core = FakeCore::new();
    let mut t = std::vec![0u32; 90];
    t[w::P_TABLE] = 0x8000;
    t[w::PF_SIZE] = 60;
    t[w::P_FIRST] = 100;
    core.set_rows_info(t);
    let inf = unsafe { rows_info(&core) };
    unsafe {
        // a registry row (code 100), a row off the 60-byte grid, below the table, no stock table
        for row in [0x1000 + 60 * 100, 0x1000 + 61, 0x0fff] {
            assert_eq!(
                set_stock_range(&core, inf, 0x1000, row, 1, 2),
                None,
                "{row:#x}"
            );
        }
        assert_eq!(set_stock_range(&core, inf, 0, 0x1000, 1, 2), None);
        // the image has no registry table
        assert_eq!(
            set_stock_range(&core, core::ptr::null(), 0x1000, 0x1000, 1, 2),
            None
        );
        assert!(core.mem.borrow().is_empty(), "nothing was written");
    }
}

/// The destination word of the LFO list (+0x24) stays the template's in an effect row and a send row: only the machines service sets it, for its own rows.
#[test]
fn an_effect_row_and_a_send_row_keep_the_destination_word_of_their_template() {
    use dkrt_test_support::FakeCore;
    let mut core = FakeCore::new();
    let mut t = std::vec![0u32; w::WORDS];
    t[w::P_TABLE] = 0x8000;
    t[w::PF_SIZE] = 0x3c;
    t[w::SPEC + 9] = 0x24;
    core.set_rows_info(t);
    let inf = unsafe { rows_info(&core) };
    unsafe {
        core.wr(0x8000 + 3 * 0x3c + 0x24, 0x1e00);
        core.wr(0x8000 + 4 * 0x3c + 0x24, 0);
        let fx = lower_fx_param_row(&core, inf, 3, 5, 0, 0x7f00, 0, 0x9100, 0x9120);
        assert_eq!(fx.word(9), 0x1e00);
        let fx = lower_fx_param_row(&core, inf, 4, 5, 0, 0x7f00, 0, 0x9100, 0x9120);
        assert_eq!(fx.word(9), 0);
        let send = lower_send_param_row(&core, inf, 4, 3, 5, 0x9100, 0x9120);
        assert_eq!(send.word(9), 0);
    }
}
