//! Fake ports for the tests of the bindings: a directory of two modules (`ONE`: `open`, `solo`; `TWO`: `bake`), a project layer and a device record.
use super::directory::Directory;
use super::fixture::*;
use super::user_bindings::Sources;
use crate::package::settings::{DeviceRecord, ProjectLayer, Settings};
use dkrt_abi::settings_scope::Scope;
use dkrt_sdk::module_owner::ModuleOwner;
use dkrt_sdk::proto::{E_SET_NOKEY, E_SET_OFF, E_SET_VALUE};
use dkrt_test_support::FakeCore;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::vec::Vec;

pub(super) const ONE: &[u8] = b"mod/one";
pub(super) const TWO: &[u8] = b"mod/two";

fn name(owner: ModuleOwner) -> &'static [u8] {
    if owner.id() == 1 {
        ONE
    } else {
        TWO
    }
}

/// The state of the project layer.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Store {
    /// No project service.
    Absent,
    /// The service is there and has no current project.
    NoCurrent,
    Open,
}

type Entries = RefCell<BTreeMap<Vec<u8>, Vec<u8>>>;

pub(super) struct FakeSettings {
    pub directory: Directory,
    project: Cell<Store>,
    entries: Entries,
    record: Entries,
    project_refusal: Cell<Option<i32>>,
    device_refusal: Cell<Option<i32>>,
}

impl FakeSettings {
    /// `open` on keys 16+22 and a CC; `solo` on a CC and keys 17+23; `idle` on nothing; `bake` on a CC alone.
    pub fn new() -> FakeSettings {
        FakeSettings::with(
            vec![key("open", 16, 22), cc("solo", 20), key("solo", 17, 23)],
            vec![cc("bake", 21)],
        )
    }

    /// The same actions, with every binding the shortcuts hold taken: eight for each module.
    pub fn full() -> FakeSettings {
        let half = dkrt_sdk::limits::SHORTCUT_BINDINGS as u16 / 2;
        let mut one = vec![key("open", 16, 22)];
        one.extend((1..half).map(|press| key("solo", 17, press)));
        let two = (0..half).map(|press| key("bake", 18, press + 1)).collect();
        FakeSettings::with(one, two)
    }

    /// Full too: `solo` on seven keys, `bake` on seven and `tail`, the last binding of all, on one.
    pub fn crowded() -> FakeSettings {
        let mut one = vec![key("open", 16, 22)];
        one.extend((1..8).map(|press| key("solo", 17, press)));
        let mut two: Vec<Bind> = (1..8).map(|press| key("bake", 18, press)).collect();
        two.push(key("tail", 19, 1));
        FakeSettings::with(one, two)
    }

    fn with(one: Vec<Bind>, two: Vec<Bind>) -> FakeSettings {
        let core = FakeCore::new();
        let mut directory = Directory::new();
        for (rec, id, actions, bindings) in [
            (
                0usize,
                ONE,
                vec![
                    action("open", "Open"),
                    action("solo", "Solo"),
                    action("idle", "Idle"),
                ],
                one,
            ),
            (
                1,
                TWO,
                vec![action("bake", "Bake"), action("tail", "Tail")],
                two,
            ),
        ] {
            core.load_module(rec as u8 + 1, id);
            let image = lay_out(0x10000 * (rec as u32 + 1), &actions, &bindings);
            directory.hold(rec, image.parse(id).unwrap()).unwrap();
            directory.publish(rec);
        }
        FakeSettings {
            directory,
            project: Cell::new(Store::Open),
            entries: RefCell::default(),
            record: RefCell::default(),
            project_refusal: Cell::new(None),
            device_refusal: Cell::new(None),
        }
    }

    pub fn settings(&self) -> Settings<Layer<'_>, Record<'_>> {
        Settings::new(Layer(self), Record(self))
    }

    pub fn sources<'a>(
        &'a self,
        settings: &'a Settings<Layer<'a>, Record<'a>>,
    ) -> Sources<'a, Layer<'a>, Record<'a>> {
        Sources {
            directory: &self.directory,
            settings,
            name,
            forgot: |_, _| {},
        }
    }

    pub fn project_is(&self, state: Store) {
        self.project.set(state);
    }

    /// Every write and remove of the project answers `status` from now on.
    pub fn refuse_project(&self, status: i32) {
        self.project_refusal.set(Some(status));
    }

    pub fn refuse_device(&self, status: i32) {
        self.device_refusal.set(Some(status));
    }

    /// Both scopes spell the value of `ONE` the same.
    fn key() -> Vec<u8> {
        [&b"~b/"[..], ONE].concat()
    }

    fn of(&self, scope: Scope) -> &Entries {
        match scope {
            Scope::Project => &self.entries,
            Scope::Device => &self.record,
        }
    }

    /// The saved value of `ONE` in `scope`.
    pub fn value(&self, scope: Scope) -> Option<Vec<u8>> {
        self.of(scope).borrow().get(&FakeSettings::key()).cloned()
    }

    pub fn set(&self, scope: Scope, value: &[u8]) {
        self.of(scope)
            .borrow_mut()
            .insert(FakeSettings::key(), value.to_vec());
    }
}

fn read(value: Option<&Vec<u8>>, out: &mut [u8]) -> i32 {
    match value {
        None => E_SET_NOKEY,
        Some(v) if v.len() > out.len() => E_SET_VALUE,
        Some(v) => {
            out[..v.len()].copy_from_slice(v);
            v.len() as i32
        }
    }
}

pub(super) struct Layer<'a>(&'a FakeSettings);

impl ProjectLayer for Layer<'_> {
    unsafe fn get(&self, id: &[u8], key: &[u8], out: &mut [u8]) -> Option<i32> {
        if self.0.project.get() != Store::Open {
            return None;
        }
        let entries = self.0.entries.borrow();
        let value = entries.get(&[id, b"/", key].concat())?;
        Some(read(Some(value), out))
    }

    unsafe fn put(&self, id: &[u8], key: &[u8], value: &[u8]) -> i32 {
        match (self.0.project.get(), self.0.project_refusal.get()) {
            (Store::Open, None) => {
                self.0
                    .entries
                    .borrow_mut()
                    .insert([id, b"/", key].concat(), value.to_vec());
                0
            }
            (Store::Open, Some(refusal)) => refusal,
            _ => E_SET_OFF,
        }
    }

    unsafe fn remove(&self, id: &[u8], key: &[u8]) -> i32 {
        match (self.0.project.get(), self.0.project_refusal.get()) {
            (Store::Open, None) => {
                self.0
                    .entries
                    .borrow_mut()
                    .remove(&[id, b"/", key].concat());
                0
            }
            (Store::Open, Some(refusal)) => refusal,
            _ => E_SET_OFF,
        }
    }
}

pub(super) struct Record<'a>(&'a FakeSettings);

impl DeviceRecord for Record<'_> {
    unsafe fn get(&self, key: &[u8], out: &mut [u8]) -> i32 {
        read(self.0.record.borrow().get(key), out)
    }

    unsafe fn put(&self, key: &[u8], value: &[u8]) -> i32 {
        if let Some(refusal) = self.0.device_refusal.get() {
            return refusal;
        }
        self.0
            .record
            .borrow_mut()
            .insert(key.to_vec(), value.to_vec());
        0
    }

    unsafe fn module_client(&self) -> i32 {
        unreachable!()
    }
    unsafe fn module_get(&self, _: u32, _: *const u8, _: *mut u8, _: u32) -> i32 {
        unreachable!()
    }
    unsafe fn module_put(&self, _: u32, _: *const u8, _: *const u8, _: u32) -> i32 {
        unreachable!()
    }
    unsafe fn module_remove(&self, _: u32, _: *const u8) -> i32 {
        unreachable!()
    }
    unsafe fn capacity(&self) -> (u32, u32) {
        unreachable!()
    }
}
