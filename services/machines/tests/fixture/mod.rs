//! What `machines` gives the shared suite: four example machines and what the service holds. The call lists in `modules.rs` stand for the shared fixture
//! `tests/fixtures/modules/sine` (`src/module.c`): each makes the builder calls through the owner's collection.
//!
//! The own tests of the service (`tests/*.rs`) include this module too, for the same modules and images and for `fixture(device)`.
#![allow(dead_code, unused_imports)]
use dkrt_abi::binding::TargetId;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::profiles::{ALL, DT2};
use dkrt_sdk::limits;
use dkrt_service_suite::Work;
use dkrt_service_suite::{
    manifest_of, row_kinds, AbsentRows, Changed, Declared, FakeCore, Hooks, Modules, OwnerGuard,
    Recipe, RowBuilder, RowParts, ServiceFixture, ServiceRun, Wiring,
};
use dkrt_svc_machines::machines::Machines;
use dkrt_svc_machines::published::types_of;
use dkrt_svc_machines::registry::mach_owner;
use dkrt_test_support::contract::{Fixture, Rows};

pub mod device_image;
pub mod modules;
pub mod probe;
pub mod rows;

pub use device_image::*;
pub use modules::*;
pub use probe::*;
pub use rows::*;

// the service file's source: its `service!` call is the one place that lists the parts
dkrt_service_suite::service_file!();

pub struct MachinesFixture;

/// The hooks of `dks/module.toml`.
const HOOKS: [&str; 19] = [
    "cf.machine.hook.clone.5",
    "cf.machine.hook.param_code.args",
    "cf.machine.hook.srcpage",
    "cf.machine.hook.group",
    "cf.machine.hook.type_page.count",
    "cf.machine.hook.type_page.desc",
    "cf.machine.hook.param_code.map",
    "cf.machine.hook.type_reader.load",
    "cf.machine.hook.owner_type_load",
    "cf.machine.hook.frametype",
    "cf.machine.hook.sample_split",
    "cf.machine.hook.sample_join",
    "cf.machine.hook.smoothed",
    "cf.machine.hook.list.getter",
    "cf.page.hook.source_draw",
    "cf.page.hook.source_code",
    "cf.page.hook.source_key",
    "cf.page.hook.source_turn",
    "cf.page.hook.source_multi",
];

/// The first run-time machine type of the device.
pub fn dyn_first(device: u32) -> u32 {
    ALL.iter()
        .find(|p| p.id == device)
        .expect("a device profile")
        .dyn_type_first
}

/// The first run-time machine type of the devices the own tests run on (the same on both).
pub const DYN_TYPE_FIRST: u32 = DT2.dyn_type_first;

impl ServiceFixture for MachinesFixture {
    type Service = Machines;
    const WORK: Work =
        // a processor's retirement does go on after the call: the loader owns that wait (`Loader::retire_processor`, asked until OK before the memory goes)
        Work::Nothing("it starts no load or save: every write ends with its call or its pass");

    /// `a_changed` has the key of `a` (`sine`), the same rows and other names, default and range; `b` is another module with a second parameter; `refused` has a keys table without
    /// the machine's row, which the commit refuses.
    fn modules() -> Modules {
        Modules {
            a: module(0, keys_a, sine, 1),
            a_changed: Changed::Module(module(0, keys_a, sine_alt, 2)),
            b: module(1, keys_b, sine_two, 3),
            refused: module(2, keys_none, sine, 1),
        }
    }

    fn state(core: &FakeCore) -> Vec<u32> {
        state(core)
    }

    fn image(core: &mut FakeCore) {
        image(core)
    }

    fn kept(core: &FakeCore, addr: u32, value: u32) -> Option<&'static str> {
        kept(core, addr, value)
            .then_some("a released row holds the free values of its table (`device_image::kept`)")
    }

    fn salt_same() -> &'static [(&'static str, &'static str)] {
        &[
            ("settings", "a load writes no setting"),
            (
                "state",
                "a_changed has the keys of a: the same rows, owners and type ids",
            ),
        ]
    }

    fn rows() -> Rows {
        Rows {
            bytes,
            reset: reset_shared,
            kept: kept_rows,
            without_placeholders,
            by_type,
            placeholder_rows,
        }
    }

    fn enable() -> &'static [(u32, u32, u32)] {
        &ENABLE
    }

    /// `types` is leased at the machine's own number in the platform table `machine_type_rows` (`RowTable::add_at`), not counted by `pool_claim`; the package manager judges it at
    /// load. `voice_rows` is claimed by the DSP part. `voice_cost` draws from the DSP cost pool of the runtime.
    fn pools_judged_elsewhere() -> &'static [(&'static str, &'static str)] {
        &[
            (
                "types",
                "a machine leases the row of its own number; the package manager counts the types at load",
            ),
            (
                "voice_rows",
                "claimed by the service's DSP part, not by pool_claim; a full table is refused in tests/dsp_checks.rs (E_DSP_ROWS)",
            ),
            (
                "voice_cost",
                "draws from core.dsp_cost, which the package manager judges from the DSP cost of the module",
            ),
        ]
    }

    fn absent_rows() -> Option<AbsentRows> {
        Some(absent_rows)
    }

    fn rules() -> bool {
        true
    }

    /// The row's unload vacates its knob rows through the loader.
    const VACATES_ON_DETACH: bool = true;

    /// The one knob of `sine`, for the module name the made core gives.
    fn parameters() -> Vec<Declared> {
        vec![Declared {
            id: parameter("Level"),
            kit: false,
            min: 0,
            max: 127 << 8,
        }]
    }

    /// Another machine is on it.
    fn absent_track() -> Option<u32> {
        Some(1)
    }

    fn tracks(core: &FakeCore) {
        let mut ids = [0u8; 8];
        assert!(
            types_of(core, &reg().types, 1, &mut ids) > 0,
            "A has a machine"
        );
        for track in (0..16).filter(|&t| Some(t) != Self::absent_track()) {
            core.track_types
                .borrow_mut()
                .insert(track, i32::from(ids[0]));
        }
    }

    fn hooks(h: &mut Hooks) {
        h.elsewhere(
            &HOOKS,
            "assembler on the ColdFire core (dks/src/hooks*.s); the host runs no m68k. The Rust the entries call is run by tests/file.rs, tests/list_rebuild.rs and the unit tests \
             of `native_page`, and the hooks run in the machine device tests",
        );
    }
}

/// The parameter `id` of the module name the made core answers with.
pub fn parameter(id: &str) -> TargetId {
    TargetId::new(dkheader::name_hash("fake"), dkheader::name_hash(id))
}

/// The row and the guard of the service file, as `service_contract!` makes them.
pub fn wiring() -> Wiring {
    Wiring {
        row: file::dk_svc_row(),
        owner: OwnerGuard {
            start: || {
                file::dk_svc_start().expect("start");
            },
            stop: file::dk_svc_stop,
            hold: |f| {
                file::DK_SVC_OWNER.run((), |_| f());
            },
            refused: || file::DK_SVC_OWNER.refused(),
        },
    }
}

/// The parts the file adopts, read from the row its `service!` call declares: the recipe of the own tests (the suite makes the same).
pub struct MachinesRecipe;

impl Recipe for MachinesRecipe {
    const VACATES_ON_DETACH: bool = <MachinesFixture as ServiceFixture>::VACATES_ON_DETACH;
    type P = Machines;
    const WORK: Work = Work::Nothing("as MachinesFixture");
    const NAME: &'static str = "machines";
    fn parts(b: RowBuilder<Machines>) -> RowBuilder<Machines> {
        let row = RowParts::of(wiring().row);
        let kinds = row_kinds(wiring().row);
        dkrt_service_suite::__dk_adopt_parts!(Machines, b, row, kinds)
    }
}

/// The suite's fixture of this service on `device`, for the own tests that drive a `Lifecycle` of their own.
pub fn fixture(device: u32) -> Fixture {
    ServiceRun::of::<MachinesFixture>(&manifest_of(env!("CARGO_MANIFEST_DIR")), device, wiring()).f
}

/// The service's own view: who owns the machine, parameter and page rows, and the type numbers each owner has.
pub fn state(core: &FakeCore) -> Vec<u32> {
    let s = reg();
    let mut v: Vec<u32> = (0..limits::MACHINE_ROWS)
        .map(|k| mach_owner(core, &reg().types, k) as u32)
        .collect();
    v.extend(
        s.params
            .consumers::<_, { limits::PARAM_ROWS }>(core)
            .iter()
            .map(|o| *o as u32),
    );
    v.extend(
        s.pages
            .consumers::<_, { limits::PAGE_ROWS }>(core)
            .iter()
            .map(|o| *o as u32),
    );
    for owner in 1..=3u8 {
        let mut ids = [0u8; 8];
        let n = types_of(core, &reg().types, owner, &mut ids) as u32;
        v.push(n);
        v.extend(ids.iter().take(n as usize).map(|i| *i as u32));
    }
    v
}
