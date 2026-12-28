//! One run of the suite: a service on one device. It holds what the cases read: the `Fixture` of the old entry, made from the `ServiceFixture` and the row, and the facts of
//! the manifest. A service's own tests can also make one by hand (`ServiceRun::new`) to run a case over a service the macro does not drive.
use crate::service_declared::Declared;
use crate::service_fixture::{Changed, HeldPool, OwnerGuard, ServiceFixture, Wiring};
use crate::service_hooks::Hooks;
use crate::service_manifest::device_name;
use crate::service_manifest::ServiceManifest;
use dkheader::name_hash;
use dkrt_abi::provider::{ProviderHandle, ProviderRow};
use dkrt_test_support::contract::Fixture;
use dkrt_test_support::FakeCore;
use std::cell::RefCell;
use std::string::String;
use std::vec::Vec;

/// A service on one device.
pub struct ServiceRun {
    /// The fixture of the old entry (`contract::cases`), which the cases of today run over.
    pub f: Fixture,
    pub manifest: ServiceManifest,
    /// How the guard of the service file is reached, when the fixture says.
    pub owner: Option<OwnerGuard>,
    /// What the fixture says of the hooks (`ServiceFixture::hooks`).
    pub hooks: Hooks,
    /// The counted pools the fixture says are judged elsewhere, each with its reason (`ServiceFixture::pools_judged_elsewhere`).
    pub judged_elsewhere: &'static [(&'static str, &'static str)],
    /// The counted pools whose limit the service keeps (`ServiceFixture::pools_held_by_the_service`).
    pub held: Vec<HeldPool>,
    /// The answers a full table pool gives besides the registry's own, each with its reason (`ServiceFixture::full_pool_answers`).
    pub full_answers: &'static [(&'static str, i32, &'static str)],
    /// What the fixture declares of the parameters of module `a` (`ServiceFixture::parameters`).
    pub parameters: Vec<Declared>,
    /// `ServiceFixture::absent_track`.
    pub absent_track: Option<u32>,
    /// `ServiceFixture::tracks`.
    pub tracks: fn(&FakeCore),
    /// The parts of the suite that did not apply on this run, each with its reason (see [`ServiceRun::not_applicable`]).
    not_applicable: RefCell<Vec<String>>,
}

impl ServiceRun {
    /// A run over the fixture `f` of the old entry, for a service the fixture trait does not describe.
    pub fn new(
        f: Fixture,
        manifest: ServiceManifest,
        owner: Option<OwnerGuard>,
        hooks: Hooks,
    ) -> ServiceRun {
        ServiceRun {
            f,
            manifest,
            owner,
            hooks,
            judged_elsewhere: &[],
            held: Vec::new(),
            full_answers: &[],
            parameters: Vec::new(),
            absent_track: None,
            tracks: |_| {},
            not_applicable: RefCell::new(Vec::new()),
        }
    }

    /// The device of the run, as its name (`dt2`).
    pub fn device(&self) -> String {
        device_name(self.f.device)
    }

    /// Say that `what` does not apply to this service on this device, and why. The reason is a fact of the service's own declaration, never a guess.
    pub fn not_applicable(&self, what: &str, why: &str) {
        self.not_applicable
            .borrow_mut()
            .push(format!("{what}: {why}"));
    }

    /// What did not apply so far, in order: what the suite said (`not_applicable`) and what the cases of the contract collected.
    pub fn skipped(&self) -> Vec<String> {
        let mut all = self.not_applicable.borrow_mut();
        all.extend(dkrt_test_support::contract::take_not_applicable());
        all.clone()
    }

    /// The service `F` on `device` (a `DeviceProfile::id` of the manifest's `[targets]`), with the row and guard of its service file.
    pub fn of<F: ServiceFixture>(
        manifest: &ServiceManifest,
        device: u32,
        wiring: Wiring,
    ) -> ServiceRun {
        let m = F::modules();
        let (a_changed, nothing) = match m.a_changed {
            Changed::Module(changed) => (changed, None),
            // no changed module: `a` again, which no area can tell from itself
            Changed::Nothing(why) => {
                assert!(
                    !why.trim().is_empty(),
                    "{}: `Changed::Nothing` needs the reason that no module can differ",
                    manifest.name()
                );
                (F::modules().a, Some(why))
            }
        };
        let kinds = row_kinds(wiring.row);
        let name: &'static str = String::leak(manifest.name().into());
        let f = Fixture {
            name,
            device,
            service: if kinds.is_empty() { 0 } else { name_hash(name) },
            kinds,
            image: image_of::<F>,
            state: F::state,
            a: m.a,
            b: m.b,
            a2: a_changed,
            enable: F::enable(),
            parks_rows: F::absent_rows().is_some(),
            kept: kept_of::<F>,
            parked: parked_of::<F>,
            kept_dsp: kept_dsp_of::<F>,
            rows: F::rows(),
            absent_rows: F::absent_rows(),
            live: F::live(),
            salt_same: nothing.map_or_else(F::salt_same, equal_everywhere),
            stateless: nothing.is_some(),
            survives: F::survives(),
            bad: m.refused,
            bad_late: F::bad_late(),
            rules: F::rules(),
            parked_knobs: F::parked_knobs(),
        };
        let mut hooks = Hooks::default();
        F::hooks(&mut hooks);
        let mut run = ServiceRun::new(f, manifest.clone(), Some(wiring.owner), hooks);
        run.judged_elsewhere = F::pools_judged_elsewhere();
        run.full_answers = F::full_pool_answers();
        run.held = F::pools_held_by_the_service();
        run.parameters = F::parameters();
        run.absent_track = F::absent_track();
        run.tracks = F::tracks;
        if let Some(why) = nothing {
            run.not_applicable(
                "a module that differs from A",
                &format!("no module can: {why}"),
            );
        }
        run
    }
}

/// The areas of two loads of one module: equal in all of them, for the reason the fixture gave.
fn equal_everywhere(why: &'static str) -> &'static [(&'static str, &'static str)] {
    Vec::leak(
        ["memory", "dsp", "settings", "state", "survives"]
            .map(|area| (area, why))
            .to_vec(),
    )
}

fn image_of<F: ServiceFixture>(core: &mut FakeCore) {
    F::image(core)
}

fn kept_of<F: ServiceFixture>(core: &FakeCore, addr: u32, value: u32) -> bool {
    F::kept(core, addr, value).is_some()
}

fn parked_of<F: ServiceFixture>(core: &FakeCore, addr: u32, value: u32) -> bool {
    F::parked(core, addr, value).is_some()
}

fn kept_dsp_of<F: ServiceFixture>(core: &FakeCore, offset: usize, value: u8) -> bool {
    F::kept_dsp(core, offset, value).is_some()
}

/// The record kinds a row declares, (kind, record length with the flags of the kind): none without a records part.
pub fn row_kinds(row: &'static ProviderRow) -> &'static [(u32, u32)] {
    // the table functions of a row ignore the instance word; it only has to be non-null for the handle
    let inst: &'static mut u32 = Box::leak(Box::new(0u32));
    // SAFETY: the row is a static of the test binary, so the whole address space is its extent; the leaked word outlives the handle.
    let handle = unsafe {
        ProviderHandle::resolve(
            row,
            0..usize::MAX,
            inst as *mut u32 as *mut core::ffi::c_void,
        )
    }
    .expect("a valid row");
    // SAFETY: the kinds are a static array of the row's records part
    unsafe { handle.kinds() }
}
