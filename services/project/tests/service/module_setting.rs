//! A module's own write to the current project.
use crate::*;
use dkrt_sdk::proto::E_SET_OFF;
use dkrt_sdk::{E_CONTEXT, OK};
use dkrt_test_support::FakeCore;

#[test]
fn a_module_writes_to_the_current_project_under_its_own_name() {
    let mut r = Rig::new();
    let mut core = FakeCore::new();
    core.name = "test/m\0".into();
    assert_eq!(
        r.p.module_setting_put(&core, b"s1", b"v"),
        E_CONTEXT,
        "no module runs"
    );
    core.source.set(1);
    assert_eq!(r.p.module_setting_put(&core, b"s1", b"v"), E_SET_OFF);
    r.rec(4, b"X", 1);
    r.load(4);
    assert_eq!(r.p.module_setting_put(&core, b"s1", b"v"), OK);
    let mut out = [0u8; 4];
    assert_eq!(r.p.scope_get(b"test/m", b"s1", &mut out), 1);
}
