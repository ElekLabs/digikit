//! `Settings` over fake ports: where each verb goes for each scope and each state of the project layer.
use super::*;
use dkrt_sdk::proto::{E_SET_FULL, E_SET_VALUE};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::string::{String, ToString};
use std::vec::Vec;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Project {
    /// No project service.
    Absent,
    /// The service is there and has no current project: it answers `E_SET_OFF`.
    Off,
    /// A current project.
    Open,
}

struct Layer<'a> {
    project: Project,
    entries: RefCell<BTreeMap<String, Vec<u8>>>,
    answer: Option<i32>,
    calls: &'a RefCell<Vec<String>>,
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).to_string()
}

impl ProjectLayer for Layer<'_> {
    unsafe fn get(&self, id: &[u8], key: &[u8], out: &mut [u8]) -> Option<i32> {
        self.calls
            .borrow_mut()
            .push(std::format!("layer.get {}/{}", text(id), text(key)));
        let entries = self.entries.borrow();
        let v = entries.get(&std::format!("{}/{}", text(id), text(key)))?;
        if v.len() > out.len() {
            return Some(E_SET_VALUE);
        }
        out[..v.len()].copy_from_slice(v);
        Some(v.len() as i32)
    }
    unsafe fn put(&self, id: &[u8], key: &[u8], value: &[u8]) -> i32 {
        self.calls.borrow_mut().push(std::format!(
            "layer.put {}/{}={}",
            text(id),
            text(key),
            text(value)
        ));
        match (self.project, self.answer) {
            (Project::Open, None) => {
                self.entries
                    .borrow_mut()
                    .insert(std::format!("{}/{}", text(id), text(key)), value.to_vec());
                0
            }
            (Project::Open, Some(a)) => a,
            _ => E_SET_OFF,
        }
    }
    unsafe fn remove(&self, id: &[u8], key: &[u8]) -> i32 {
        self.calls
            .borrow_mut()
            .push(std::format!("layer.remove {}/{}", text(id), text(key)));
        match self.project {
            Project::Open => {
                self.entries
                    .borrow_mut()
                    .remove(&std::format!("{}/{}", text(id), text(key)));
                0
            }
            _ => E_SET_OFF,
        }
    }
}

struct Record<'a> {
    entries: RefCell<BTreeMap<String, Vec<u8>>>,
    calls: &'a RefCell<Vec<String>>,
}

impl DeviceRecord for Record<'_> {
    unsafe fn get(&self, key: &[u8], out: &mut [u8]) -> i32 {
        self.calls
            .borrow_mut()
            .push(std::format!("record.get {}", text(key)));
        match self.entries.borrow().get(&text(key)) {
            Some(v) => {
                out[..v.len()].copy_from_slice(v);
                v.len() as i32
            }
            None => E_SET_NOKEY,
        }
    }
    unsafe fn put(&self, key: &[u8], value: &[u8]) -> i32 {
        self.calls
            .borrow_mut()
            .push(std::format!("record.put {}={}", text(key), text(value)));
        self.entries.borrow_mut().insert(text(key), value.to_vec());
        0
    }
    unsafe fn module_client(&self) -> i32 {
        3
    }
    unsafe fn module_get(&self, client: u32, key: *const u8, _out: *mut u8, cap: u32) -> i32 {
        self.calls.borrow_mut().push(std::format!(
            "record.module_get {client} {} {cap}",
            text(core::slice::from_raw_parts(key, 1))
        ));
        2
    }
    unsafe fn module_put(&self, client: u32, key: *const u8, _value: *const u8, len: u32) -> i32 {
        self.calls.borrow_mut().push(std::format!(
            "record.module_put {client} {} {len}",
            text(core::slice::from_raw_parts(key, 1))
        ));
        E_SET_FULL
    }
    unsafe fn module_remove(&self, client: u32, key: *const u8) -> i32 {
        self.calls.borrow_mut().push(std::format!(
            "record.module_remove {client} {}",
            text(core::slice::from_raw_parts(key, 1))
        ));
        0
    }
    unsafe fn capacity(&self) -> (u32, u32) {
        (8192, 40)
    }
}

/// The calls both ports got, and the settings over them.
fn with<R>(
    project: Project,
    answer: Option<i32>,
    f: impl FnOnce(&Settings<Layer, Record>, &RefCell<Vec<String>>) -> R,
) -> R {
    let calls = RefCell::new(Vec::new());
    let settings = Settings::new(
        Layer {
            project,
            entries: RefCell::new(BTreeMap::new()),
            answer,
            calls: &calls,
        },
        Record {
            entries: RefCell::new(BTreeMap::new()),
            calls: &calls,
        },
    );
    f(&settings, &calls)
}

const M: Owner<'static> = Owner::module(b"test/m");
const S: Owner<'static> = Owner::service(b"lfo");

#[test]
fn a_project_write_with_no_project_is_refused_and_touches_nothing() {
    for project in [Project::Absent, Project::Off] {
        with(project, None, |s, calls| unsafe {
            assert_eq!(
                s.put(Scope::Project, M, b"k", b"v"),
                Err(Refusal::NoProject)
            );
            assert_eq!(s.remove(Scope::Project, M, b"k"), Err(Refusal::NoProject));
            assert_eq!(
                s.put(Scope::Project, Owner::bindings(), b"h", b"v"),
                Err(Refusal::NoProject)
            );
            assert!(
                s.device.entries.borrow().is_empty(),
                "never a fall back to the device"
            );
            let calls = calls.borrow();
            assert!(calls.iter().all(|c| !c.starts_with("record.")), "{calls:?}");
        });
    }
}

#[test]
fn a_project_write_goes_to_the_layer_alone_under_the_modules_id() {
    with(Project::Open, None, |s, calls| unsafe {
        assert_eq!(s.put(Scope::Project, M, b"k", b"v"), Ok(()));
        assert_eq!(s.put(Scope::Project, Owner::bindings(), b"h", b"b"), Ok(()));
        assert_eq!(s.remove(Scope::Project, M, b"k"), Ok(()));
        assert_eq!(
            *calls.borrow(),
            [
                "layer.put test/m/k=v",
                "layer.put ~b/h=b",
                "layer.remove test/m/k"
            ]
        );
    });
    with(Project::Open, Some(E_SET_FULL), |s, _| unsafe {
        assert_eq!(
            s.put(Scope::Project, M, b"k", b"v"),
            Err(Refusal::Store(E_SET_FULL))
        );
    });
}

#[test]
fn a_device_write_goes_to_the_record_alone_under_the_stored_key() {
    for project in [Project::Absent, Project::Off, Project::Open] {
        with(project, None, |s, calls| unsafe {
            assert_eq!(s.put(Scope::Device, M, b"k", b"v"), Ok(()));
            assert_eq!(s.put(Scope::Device, S, b"shapes", b"w"), Ok(()));
            assert_eq!(
                s.put(Scope::Device, Owner::fx(), b"route/a/b", b"r"),
                Ok(())
            );
            assert_eq!(s.put(Scope::Device, Owner::bindings(), b"h", b"b"), Ok(()));
            assert_eq!(
                *calls.borrow(),
                [
                    "record.put test/m/k=v",
                    "record.put lfo.shapes=w",
                    "record.put fx/route/a/b=r",
                    "record.put ~b/h=b"
                ]
            );
        });
    }
}

#[test]
fn a_service_has_no_project_scope() {
    with(Project::Open, None, |s, calls| unsafe {
        let mut out = [0u8; 4];
        assert_eq!(s.put(Scope::Project, S, b"k", b"v"), Err(Refusal::Scope));
        assert_eq!(s.remove(Scope::Project, S, b"k"), Err(Refusal::Scope));
        assert_eq!(
            s.get_from(Scope::Project, S, b"k", &mut out),
            Err(Refusal::Scope)
        );
        assert!(calls.borrow().is_empty());
    });
}

#[test]
fn a_device_remove_is_refused_for_every_owner() {
    with(Project::Open, None, |s, calls| unsafe {
        for owner in [M, S, Owner::bindings()] {
            assert_eq!(s.remove(Scope::Device, owner, b"k"), Err(Refusal::Scope));
        }
        assert!(calls.borrow().is_empty());
    });
}

#[test]
fn a_read_takes_the_project_value_then_the_device_value() {
    for project in [Project::Absent, Project::Off, Project::Open] {
        with(project, None, |s, _| unsafe {
            let mut out = [0u8; 8];
            assert_eq!(s.get(M, b"k", &mut out), Err(Refusal::Store(E_SET_NOKEY)));
            s.put(Scope::Device, M, b"k", b"dev").unwrap();
            assert_eq!(s.get(M, b"k", &mut out), Ok(3));
            assert_eq!(&out[..3], b"dev");
            if project == Project::Open {
                s.put(Scope::Project, M, b"k", b"proj").unwrap();
                assert_eq!(s.get(M, b"k", &mut out), Ok(4));
                assert_eq!(&out[..4], b"proj");
                assert_eq!(s.get_from(Scope::Device, M, b"k", &mut out), Ok(3));
                assert_eq!(s.get_from(Scope::Project, M, b"k", &mut out), Ok(4));
                assert_eq!(
                    s.get_from(Scope::Project, M, b"k", &mut out[..2]),
                    Err(Refusal::Store(E_SET_VALUE))
                );
            } else {
                assert_eq!(
                    s.get_from(Scope::Project, M, b"k", &mut out),
                    Err(Refusal::Store(E_SET_NOKEY))
                );
            }
        });
    }
}

#[test]
fn the_fx_routing_is_read_from_the_project_and_falls_back_to_the_device_spelling() {
    for project in [Project::Absent, Project::Off, Project::Open] {
        with(project, None, |s, calls| unsafe {
            let (fx, mut out) = (Owner::fx(), [0u8; 4]);
            s.put(Scope::Device, fx, b"route/a/b", b"d").unwrap();
            assert_eq!(s.get(fx, b"route/a/b", &mut out), Ok(1));
            assert_eq!(&out[..1], b"d");
            if project == Project::Open {
                s.put(Scope::Project, fx, b"route/a/b", b"p").unwrap();
                assert_eq!(s.get(fx, b"route/a/b", &mut out), Ok(1));
                assert_eq!(&out[..1], b"p");
                s.remove(Scope::Project, fx, b"route/a/b").unwrap();
                assert_eq!(s.get(fx, b"route/a/b", &mut out), Ok(1));
                assert_eq!(&out[..1], b"d");
            } else {
                assert_eq!(
                    s.put(Scope::Project, fx, b"route/a/b", b"p"),
                    Err(Refusal::NoProject)
                );
            }
            let calls = calls.borrow();
            assert_eq!(calls[0], "record.put fx/route/a/b=d");
            assert_eq!(calls[1], "layer.get ~fx/route/a/b");
        });
    }
}

#[test]
fn a_service_reads_the_device_alone_and_the_layer_is_not_asked() {
    with(Project::Open, None, |s, calls| unsafe {
        let mut out = [0u8; 4];
        s.put(Scope::Device, S, b"shapes", b"ab").unwrap();
        assert_eq!(s.get(S, b"shapes", &mut out), Ok(2));
        assert!(calls.borrow().iter().all(|c| !c.starts_with("layer.")));
    });
}

#[test]
fn a_key_the_rules_refuse_is_refused_before_any_port_is_called() {
    with(Project::Open, None, |s, calls| unsafe {
        let mut out = [0u8; 4];
        let refused = Refusal::Store(E_SET_KEY);
        let bad = Err(refused);
        let bad_read: Result<u32, Refusal> = Err(refused);
        for scope in [Scope::Project, Scope::Device] {
            assert_eq!(s.put(scope, M, b"a/b", b"v"), bad);
            assert_eq!(s.put(scope, M, b"", b"v"), bad);
            assert_eq!(s.get_from(scope, M, b"a/b", &mut out), bad_read);
        }
        assert_eq!(s.get(M, b"a..b", &mut out), bad_read);
        assert_eq!(
            s.put(Scope::Device, Owner::module(b"~b"), b"k", b"v"),
            bad,
            "no module takes the bindings' prefix"
        );
        assert!(calls.borrow().is_empty());
    });
}

#[test]
fn the_modules_rule_is_the_resident_sequence_and_its_answer() {
    with(Project::Open, None, |s, calls| unsafe {
        let mut out = [0u8; 4];
        assert_eq!(s.module_get(1, b"k\0".as_ptr(), out.as_mut_ptr(), 4), Ok(2));
        assert_eq!(
            s.put_with_card_copy(1, b"k\0".as_ptr(), b"v".as_ptr(), 1),
            Err(Refusal::Store(E_SET_FULL))
        );
        assert_eq!(s.remove_with_card_copy(1, b"k\0".as_ptr()), Ok(()));
        assert_eq!(
            *calls.borrow(),
            [
                "record.module_get 1 k 4",
                "record.module_put 1 k 1",
                "record.module_remove 1 k"
            ]
        );
        assert_eq!(s.module_client(), 3);
        assert_eq!(s.capacity(), (8192, 40));
    });
}
