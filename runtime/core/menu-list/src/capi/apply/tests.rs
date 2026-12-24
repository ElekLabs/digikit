extern crate std;

use super::{leave_result, plan_result, step_result, toggle_result};

/// The `DKM_*` numbers are written once, in C; the Rust answers must be the same.
#[test]
fn the_answers_are_the_ones_of_the_header() {
    let header = include_str!("../../../../../apps/digikit-menu/src/dkm_apply.h");
    for (name, value) in [
        ("DKM_LEAVE_CLOSE", leave_result::CLOSE),
        ("DKM_LEAVE_ASK", leave_result::ASK),
        ("DKM_LEAVE_ASK_RESTART", leave_result::ASK_RESTART),
        ("DKM_TOGGLE_DOES_NOT_FIT", toggle_result::DOES_NOT_FIT),
        ("DKM_TOGGLE_DONE", toggle_result::DONE),
        ("DKM_TOGGLE_PATH_TOO_LONG", toggle_result::PATH_TOO_LONG),
        ("DKM_PLAN_RESTART", plan_result::RESTART),
        ("DKM_PLAN_NOTHING", plan_result::NOTHING),
        ("DKM_PLAN_RUN", plan_result::RUN),
        ("DKM_STEP_IDLE", step_result::IDLE),
        ("DKM_STEP_RUNNING", step_result::RUNNING),
        ("DKM_STEP_CHANGED", step_result::CHANGED),
        ("DKM_STEP_NEXT", step_result::NEXT),
        ("DKM_STEP_DONE", step_result::DONE),
        ("DKM_STEP_FAILED", step_result::FAILED),
    ] {
        let rest = header
            .split(&[name, " ="].concat())
            .nth(1)
            .unwrap_or_else(|| panic!("{name} is not in dkm_apply.h"));
        let number: u32 = rest
            .trim_start()
            .split(|c: char| !c.is_ascii_digit())
            .next()
            .unwrap()
            .parse()
            .unwrap();
        assert_eq!(number, value, "{name}");
    }
}

#[test]
fn the_unknown_total_is_the_one_of_the_scans_header() {
    let header = include_str!("../../../../../apps/digikit-menu/src/dkm_scan.h");
    let value = std::format!("#define DKM_UNKNOWN {:#x}u", super::TOTAL_UNKNOWN);
    assert!(header.contains(&value), "{value}");
}
