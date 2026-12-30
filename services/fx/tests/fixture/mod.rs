//! What `fx` gives the shared suite: four example effects and what the service holds. The declarations in `modules.rs` stand for the shared fixtures
//! `tests/fixtures/modules/dyn-fx-gain` and `dyn-fx-gain-b`: each declares what its `src/module.c` declares, as the entries the core gives (the owner is the one the
//! suite's driver started). The image (`image.rs`) is the test device's: 3 page rows, 2 send cells, the knob and send blocks of the parameter table.
//!
//! The own tests of the service (`tests/*.rs`) include this module too, for the same modules and images and for `fixture(device)`, the suite's fixture of one device.
#![allow(dead_code)]
use dkrt_abi::binding::TargetId;
use dkrt_service_suite::Work;
use dkrt_service_suite::{
    manifest_of, row_kinds, Changed, Declared, FakeCore, Hooks, Modules, Recipe, RowBuilder,
    RowParts, ServiceFixture, ServiceRun, Wiring,
};
use dkrt_svc_fx::fx::Fx;
use dkrt_test_support::contract::{Fixture, Late, Rows};

pub mod device_image;
pub mod modules;
pub mod probe;
pub mod project;

pub use device_image::*;
pub use modules::*;

// the service file's source: its `service!` call is the one place that lists the parts
dkrt_service_suite::service_file!();

pub struct FxFixture;

/// The hooks are assembler (`dks/src/hooks.rs`): the host runs no m68k.
const HOOKS: [&str; 9] = [
    "cf.page.hook.page_desc",
    "cf.page.hook.tab_label_test",
    "cf.page.hook.filter_graph_test",
    "cf.page.hook.fx_array.load",
    "cf.page.hook.fx_array.init_exit",
    "cf.page.hook.sound_load_exit",
    "cf.page.hook.kit_assign",
    "cf.page.hook.kit_load_empty",
    "cf.page.hook.master_page_draw.default",
];

impl ServiceFixture for FxFixture {
    type Service = Fx;
    const WORK: Work = Work::Nothing(
        "it starts no load or save: the stock save writes its values through project",
    );

    /// `a_changed` has the keys of `a` and other names, MIX and default, and runs on the master: the page of the effect and the send cell (`a` takes one) differ.
    /// `refused` has a keys table without the effect's row: its `init` names an effect index the table does not have, which the commit refuses.
    fn modules() -> Modules {
        Modules {
            a: module(0, keys_a, dyn_fx_gain_send, 1),
            a_changed: Changed::Module(module(0, keys_a, fx_alt_master, 2)),
            b: module(1, keys_b, dyn_fx_gain_b_send, 3),
            refused: module(2, keys_none, dyn_fx_gain, 1),
        }
    }

    fn state(core: &FakeCore) -> Vec<u32> {
        state(core)
    }

    fn image(core: &mut FakeCore) {
        image(core)
    }

    /// The name and title words of a page row (offsets 0 and 4) point to the service's empty string, so no word of the row points to the effect that left.
    fn kept(core: &FakeCore, addr: u32, value: u32) -> Option<&'static str> {
        kept(core, addr, value).then_some(
            "a page row's strings point to the empty string, and the kit hooks keep the id and defaults of a parked row",
        )
    }

    fn parked(core: &FakeCore, addr: u32, value: u32) -> Option<&'static str> {
        device_image::parked(core, addr, value).then_some(
            "the kit hooks keep the id and defaults of a row that has no placed effect now",
        )
    }

    fn salt_same() -> &'static [(&'static str, &'static str)] {
        // the route of an effect is a setting of the FX ROUTING popup; a module load never writes one
        &[("settings", "a load writes no setting")]
    }

    fn rows() -> Rows {
        Rows {
            bytes: dsp_rows_bytes,
            kept: kept_rows,
            ..Rows::NONE
        }
    }

    /// The pc word of each of the four effect rows of the image.
    fn enable() -> &'static [(u32, u32, u32)] {
        &ENABLE
    }

    fn live() -> Option<fn(&FakeCore)> {
        LIVE
    }

    /// Four effects where the image has page rows for three: the fourth finds no page row, which `apply` refuses (`E_PAGE_FULL`).
    fn bad_late() -> Option<Late> {
        Some(Late {
            bad: four_rows(keys_four, four_effects),
            same_but_ok: four_rows(keys_three, three_effects),
            // four DSP rows are all the image has: nothing fits beside B
            beside_b: false,
        })
    }

    /// `slots` is claimed by the effect record (`claims = { slots = 1 }`) and judged by the package manager from the device's `fx_slots`; the service takes no unit of it. `cost` draws from the
    /// DSP cost pool of the runtime.
    fn pools_judged_elsewhere() -> &'static [(&'static str, &'static str)] {
        &[
            ("slots", "the effect record claims it and the package manager judges it at load; the service takes no unit at run time"),
            ("cost", "draws from core.dsp_cost, which the package manager judges from the DSP cost of the module"),
        ]
    }

    /// The effect's parameter rows and send rows are leased at places of their own (`RowTable::add_at`), and the table answers a place that is taken with its own status, `E_BUSY`.
    fn full_pool_answers() -> &'static [(&'static str, i32, &'static str)] {
        const WHY: &str = "the rows of an effect have places of their own: a full table answers with the table's status for a place that is taken";
        &[
            ("param_rows", dkrt_sdk::E_BUSY, WHY),
            ("send_rows", dkrt_sdk::E_BUSY, WHY),
        ]
    }

    fn rules() -> bool {
        true
    }

    /// The row's unload vacates its knob rows through the loader.
    const VACATES_ON_DETACH: bool = true;

    /// The GAIN knob of `dyn_fx_gain`, for the module name the made core gives. It is the kit's: the raw range of the kit's array.
    fn parameters() -> Vec<Declared> {
        vec![Declared {
            id: TargetId::new(dkheader::name_hash("fake"), dkheader::name_hash("Gain")),
            kit: true,
            min: 0,
            max: 0x7f00,
        }]
    }

    fn hooks(h: &mut Hooks) {
        h.elsewhere(
            &HOOKS,
            "assembler on the ColdFire core (dks/src/hooks.rs); the host runs no m68k. The tables the hooks read are the host tests of tests/bound_table.rs, kit_defaults.rs and \
             page_rows.rs, and the hooks run in the device tests of tests/pages, tests/send and tests/routes",
        );
    }
}

/// The row and the guard of the service file, as `service_contract!` makes them.
pub fn wiring() -> Wiring {
    Wiring {
        row: file::dk_svc_row(),
        owner: dkrt_service_suite::OwnerGuard {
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
pub struct FxRecipe;

impl Recipe for FxRecipe {
    const VACATES_ON_DETACH: bool = <FxFixture as ServiceFixture>::VACATES_ON_DETACH;
    type P = Fx;
    const WORK: Work = Work::Nothing("as FxFixture");
    const NAME: &'static str = "fx";
    fn parts(b: RowBuilder<Fx>) -> RowBuilder<Fx> {
        let row = RowParts::of(wiring().row);
        let kinds = row_kinds(wiring().row);
        dkrt_service_suite::__dk_adopt_parts!(Fx, b, row, kinds)
    }
}

/// The folder of this service: the fixture is also compiled into a test of another crate (`runtime/core/scenarios`, `tests/fx_project`), so it is looked for upwards from
/// the crate that compiles it.
fn service_dir() -> String {
    let here = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let dir = here
        .ancestors()
        .map(|up| up.join("services/fx"))
        .find(|dir| dir.join("dks/module.toml").is_file())
        .expect("services/fx above the crate");
    dir.to_str().expect("a UTF-8 path").into()
}

/// The suite's fixture of this service on `device`, for the own tests that drive a `Lifecycle` of their own.
///
/// Its `a` and `b` are the two effects that run on the master (`dyn-fx-gain`, `dyn-fx-gain-b`) and its `a2` the effect `fx_alt`, which defaults to the send bus: the own tests are about what a master effect and a send effect do differently, and name the
/// send effects they need. The suite's `a` and `b` take a send cell as well, so that the pools of the service are claimed.
pub fn fixture(device: u32) -> Fixture {
    let f = ServiceRun::of::<FxFixture>(&manifest_of(&service_dir()), device, wiring()).f;
    Fixture {
        a: module(0, keys_a, dyn_fx_gain, 1),
        b: module(1, keys_b, dyn_fx_gain_b, 3),
        a2: module(0, keys_a, fx_alt, 2),
        ..f
    }
}

/// The same with another image.
pub fn fixture_with(device: u32, image: fn(&mut FakeCore)) -> Fixture {
    Fixture {
        image,
        ..fixture(device)
    }
}
