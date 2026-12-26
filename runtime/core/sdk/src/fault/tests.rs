use super::*;

fn text(r: &Row) -> &str {
    core::str::from_utf8(&r.b[..r.n]).unwrap()
}

fn name(s: &str) -> [u8; 16] {
    let mut n = [0u8; 16];
    n[..s.len()].copy_from_slice(s.as_bytes());
    n
}

fn rows_of(f: &Fault) -> [Row; ROWS] {
    let mut out = [Row::new(), Row::new(), Row::new(), Row::new()];
    assert_eq!(rows(f, &mut out), 3);
    out
}

#[test]
fn a_record_decodes_to_what_was_encoded() {
    let f = Fault {
        kind: KIND_DSP,
        site: SITE_FX_SEND,
        stage: STAGE_CALL,
        id: 96,
        step: 3,
        at: 0x0002_0004,
        runtime: 0x0005_0300,
        name: name("test/dyn-fx-hang"),
    };
    assert_eq!(Fault::decode(&f.encode()), Some(f));
}

#[test]
fn a_value_that_is_not_a_fault_record_is_refused() {
    let mut b = Fault {
        kind: KIND_CPU,
        ..Fault::empty()
    }
    .encode();
    assert!(Fault::decode(&b[..BYTES - 1]).is_none());
    b[0] ^= 1;
    assert!(Fault::decode(&b).is_none());
    // a kind that is neither
    assert!(Fault::decode(
        &Fault {
            kind: 7,
            ..Fault::empty()
        }
        .encode()
    )
    .is_none());
}

#[test]
fn a_dsp_stop_in_a_send_effect_names_the_module_site_and_step() {
    let f = Fault {
        kind: KIND_DSP,
        site: SITE_FX_SEND,
        stage: STAGE_CALL,
        step: 3,
        name: name("test/dyn-fx-hang"),
        ..Fault::empty()
    };
    let r = rows_of(&f);
    assert_eq!(
        (text(&r[0]), text(&r[1]), text(&r[2])),
        ("FAULT: DSP STOP", "IN DYN-FX-HANG", "FX SEND STEP 3")
    );
}

#[test]
fn without_a_module_step_the_row_shows_the_core_step() {
    let f = Fault {
        kind: KIND_DSP,
        site: SITE_FX_MASTER,
        stage: STAGE_CALL,
        name: name("fx/gain"),
        ..Fault::empty()
    };
    assert_eq!(text(&rows_of(&f)[2]), "FX MASTER CALL");
    let f = Fault {
        kind: KIND_DSP,
        site: SITE_VOICE,
        stage: STAGE_RET,
        step: 0,
        name: name("test/hang-d"),
        ..Fault::empty()
    };
    assert_eq!(text(&rows_of(&f)[2]), "VOICE RET");
    let f = Fault {
        kind: KIND_DSP,
        site: SITE_VOICE,
        stage: STAGE_CALL,
        step: 12,
        ..Fault::empty()
    };
    let r = rows_of(&f);
    assert_eq!((text(&r[1]), text(&r[2])), ("IN UNKNOWN", "VOICE STEP 12"));
}

#[test]
fn a_cpu_crash_shows_the_pc_and_a_long_name_is_cut_to_the_row() {
    let f = Fault {
        kind: KIND_CPU,
        at: 0x0012_a4f0,
        name: name("author/abcdefghi"),
        ..Fault::empty()
    };
    let r = rows_of(&f);
    assert_eq!(text(&r[0]), "FAULT: CPU CRASH");
    assert_eq!(text(&r[2]), "PC 0012A4F0");
    assert_eq!(text(&r[1]), "IN ABCDEFGHI");
    let f = Fault {
        kind: KIND_CPU,
        at: 0x4001_0000,
        ..Fault::empty()
    };
    assert_eq!(text(&rows_of(&f)[1]), "IN FIRMWARE");
}

#[test]
fn a_crash_while_a_module_was_running_says_so() {
    let f = Fault {
        kind: KIND_CPU,
        site: SITE_RUNNING,
        at: 0x4001_0000,
        name: name("abcdefghijklmnop"),
        ..Fault::empty()
    };
    let mut out = [Row::new(), Row::new(), Row::new(), Row::new()];
    assert_eq!(rows(&Fault::decode(&f.encode()).unwrap(), &mut out), 4);
    let shown: [&str; 4] = [0, 1, 2, 3].map(|i| text(&out[i]));
    assert_eq!(
        shown,
        [
            "FAULT: CPU CRASH",
            "WHILE ABCDEFGHIJKL",
            "WAS RUNNING",
            "PC 40010000"
        ]
    );
}

#[test]
fn the_record_keeps_a_longer_name_than_the_about_row_shows() {
    let f = Fault {
        kind: KIND_CPU,
        name: name("abcdefghijklmnop"),
        ..Fault::empty()
    };
    // all 16 bytes of the name survive the record, with no NUL; the row is `IN ` and 15 characters
    assert_eq!(Fault::decode(&f.encode()).map(|g| g.name), Some(f.name));
    assert_eq!(text(&rows_of(&f)[1]), "IN ABCDEFGHIJKLMNO");
}

#[test]
fn a_panic_names_the_runtime_and_has_no_pc_row() {
    let f = Fault {
        kind: KIND_PANIC,
        name: name("runtime"),
        ..Fault::empty()
    };
    assert_eq!(Fault::decode(&f.encode()), Some(f));
    let mut out = [Row::new(), Row::new(), Row::new(), Row::new()];
    assert_eq!(rows(&f, &mut out), 2);
    assert_eq!(
        (text(&out[0]), text(&out[1])),
        ("FAULT: CPU PANIC", "IN RUNTIME")
    );
}

#[test]
fn no_row_is_longer_than_a_menu_row() {
    let f = Fault {
        kind: KIND_DSP,
        site: SITE_FX_MASTER,
        stage: STAGE_CALL,
        step: 4_000_000_000,
        name: name("aaaaaaaaaaaaaaaa"),
        ..Fault::empty()
    };
    for r in rows_of(&f).iter().take(3) {
        assert!(r.n <= ROW);
    }
}

#[test]
fn the_longest_row_fits_the_about_page_of_the_dt2() {
    let f = Fault {
        kind: KIND_DSP,
        site: SITE_FX_MASTER,
        stage: STAGE_CALL,
        step: 255,
        name: name("aaaaaaaaaaaaaaaa"),
        ..Fault::empty()
    };
    let r = rows_of(&f);
    assert_eq!(text(&r[2]), "FX MASTER STEP 255");
    for row in r.iter().take(3) {
        assert!(row.n <= 18);
    }
}

#[test]
fn the_tail_leaves_out_periodic_info_events() {
    use crate::gen_sdk::logk;
    assert!(!tail_keeps(logk::DSP_DIAG, 0));
    assert!(!tail_keeps(logk::HEALTH, 0));
    assert!(tail_keeps(logk::DSP_DIAG, logk::F_ERROR));
    assert!(tail_keeps(logk::HEALTH, logk::F_ERROR));
    assert!(tail_keeps(logk::MOD_LOAD, 0));
    assert!(tail_keeps(logk::MOD_DSP, 0));
}
