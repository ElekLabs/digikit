//! The FUNC state the machines service reads from core/input's capture table (`input_keys_info`).
use dkrt_sdk::logk;
use dkrt_svc_machines::controls::key_capture::{func_held, reset};
use dkrt_test_support::contract::locked;
use dkrt_test_support::{FakeCore, ServiceCall};

const CAPTURE: u32 = 0x7000_0000;
const LEN: u32 = 64;

/// A DT2 core whose image has the table with these words (magic, version) and the capture of `down`: the panel codes held.
fn core(magic: u32, version: u32, down: &[u32]) -> FakeCore {
    let mut core = FakeCore::new();
    core.device = dkrt_abi::profiles::DT2.id;
    let mut words = vec![0u32; 11];
    words[0] = magic;
    words[1] = version;
    words[9] = CAPTURE;
    words[10] = LEN;
    core.info_tables
        .push((dkheader::name_hash("input_keys_info"), words));
    for &code in down {
        core.mem.borrow_mut().insert(CAPTURE + 4 * code, 1);
    }
    core
}

fn func_code() -> u32 {
    dkrt_abi::profiles::DT2.key_code(dkrt_sdk::keys::FUNC)
}

fn logs(core: &FakeCore) -> Vec<(u16, u16, [u32; 5])> {
    core.calls()
        .iter()
        .filter_map(|c| match c {
            ServiceCall::Log { kind, flags, args } => Some((*kind, *flags, *args)),
            _ => None,
        })
        .collect()
}

#[test]
fn func_is_held_while_its_capture_word_is_set() {
    let _g = locked();
    reset();
    assert_ne!(func_code(), 0);
    assert!(unsafe { func_held(&core(0x4b45_5953, 2, &[func_code()])) });
    assert!(!unsafe { func_held(&core(0x4b45_5953, 2, &[func_code() + 1])) });
}

#[test]
fn a_missing_or_old_table_answers_not_held_and_is_logged_once() {
    let _g = locked();
    for (magic, version, logged) in [(0, 0, 0), (0x4b45_5953, 1, 1)] {
        reset();
        let core = core(magic, version, &[func_code()]);
        assert!(!unsafe { func_held(&core) });
        assert!(!unsafe { func_held(&core) });
        assert_eq!(
            logs(&core),
            [(logk::KEY_CAPTURE_ABSENT, logk::F_KEEP, [2, logged, 0, 0, 0])],
            "once, with the version found"
        );
    }
    reset();
    let none = FakeCore::new();
    assert!(!unsafe { func_held(&none) });
    assert_eq!(logs(&none).len(), 1, "no table at all is logged too");
}
