//! Every settings call answers the same through the real core, through a service file's C shape (`ImportCore` over the runtime's shims) and on `FakeCore`, with a project and
//! without one.
use crate::package::core_api::{CoreApi, FakeCore, REAL_CORE};
use crate::settings::tests as fake;
use dkrt_abi::settings_owner::Owner;
use dkrt_abi::settings_scope::Scope;
use dkrt_svc_rt::ImportCore;
use std::string::String;
use std::vec::Vec;

/// What every call of one run answered: its status and, for a read, the bytes.
unsafe fn answers<C: CoreApi>(core: &C) -> Vec<String> {
    let owners = [
        Owner::module(b"test/m"),
        Owner::service(b"lfo"),
        Owner::fx(),
        Owner::bindings(),
    ];
    let mut said = Vec::new();
    for owner in owners {
        for key in [&b"k"[..], b"a/b", b""] {
            let read = |said: &mut Vec<String>, what: &str| {
                let mut out = [0u8; 8];
                let mut short = [0u8; 1];
                for scope in [Scope::Project, Scope::Device] {
                    let r = core.settings_get_from(scope, owner, key, &mut out);
                    said.push(std::format!("{what} get_from {scope:?}: {r:?} {out:?}"));
                }
                let r = core.settings_get(owner, key, &mut out);
                said.push(std::format!("{what} get: {r:?} {out:?}"));
                let r = core.settings_get(owner, key, &mut short);
                said.push(std::format!("{what} short get: {r:?}"));
            };
            read(&mut said, "empty");
            for (scope, value) in [(Scope::Device, b"dev"), (Scope::Project, b"prj")] {
                let r = core.settings_put(scope, owner, key, value);
                said.push(std::format!("{owner:?} {key:?} put {scope:?}: {r:?}"));
                read(&mut said, "after put");
            }
            for scope in [Scope::Device, Scope::Project] {
                let r = core.settings_remove(scope, owner, key);
                said.push(std::format!("{owner:?} {key:?} remove {scope:?}: {r:?}"));
                read(&mut said, "after remove");
            }
        }
    }
    said
}

#[test]
fn every_settings_call_answers_the_same_on_the_real_core_its_c_shape_and_the_fake() {
    let _g = crate::test_lock::LOCK
        .lock_with_package()
        .unwrap_or_else(|e| e.into_inner());
    for project in [false, true] {
        unsafe {
            fake::setup(project);
            let real = answers(&REAL_CORE);
            fake::teardown();
            fake::setup(project);
            let imports = answers(&ImportCore);
            fake::teardown();
            let core = FakeCore::new();
            if project {
                *core.project.borrow_mut() = Some(Vec::new());
            }
            let faked = answers(&core);
            for (i, want) in real.iter().enumerate() {
                assert_eq!(&imports[i], want, "C shape, project {project}");
                assert_eq!(&faked[i], want, "FakeCore, project {project}");
            }
            assert_eq!((imports.len(), faked.len()), (real.len(), real.len()));
        }
    }
}
