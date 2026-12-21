//! What `project` gives the shared suite: three example modules and what the service holds. The service owns no record kind and no pool. A module's input is its settings: with
//! the service loaded the runtime writes them through to the current project (`scope_put`), so the modules below put one value in their `init`, as the runtime does for a
//! `dk_settings_put`. That data is the project's, not the module's: it stays after the module unloads, until the project goes (`survives`). The suite leaves it out of "the state is
//! back at its start" and every other lifecycle check applies; the current slot (`state`) must come back. The module that must be refused makes a record of a kind no service owns,
//! which the loader refuses at the commit.
//!
//! The live job (a project change reloads the modules whose settings changed) is a rule of the service's `install` (tests/service/) and of the runtime's `settings_reload`;
//! the suite has no hot-reload fixture.
use dkrt_abi::provider::ProviderRow;
use dkrt_service_suite::{
    subject, Changed, Dsp, FakeCore, Init, KeysCopy, Module, Modules, ServiceFixture,
};
use dkrt_svc_project::{dkp, ProjectService};

// the service file's source: its `service!` call is the one place that lists the parts. Its paths (`crate::glue`, `crate::hooks`, `crate::DK_SVC_OWNER`) name the root of the test
// crate, where `service_contract!(.., file)` re-exports the public names of this module.
#[allow(dead_code, clippy::missing_safety_doc)]
#[path = "../dks/src/lib.rs"]
pub mod file;

#[path = "host/mod.rs"]
mod host;
use host::{hook_slot, TestHost};

/// The owner over the test host: one project (slot 3) in the firmware list. The file's own owner (`file::Owner`) reads the firmware's list, which a host build does not have, so no
/// project could become current on it.
type Owner = ProjectService<TestHost>;

pub struct ProjectFixture;

/// A project is current (slot 3): what the stock firmware's project list gives the tick. Once; later calls find it current.
fn current(p: &mut Owner) {
    if p.slot() == 3 {
        return;
    }
    hook_slot(3);
    p.pass();
    for _ in 0..4 {
        p.pass();
    }
    assert_eq!(p.slot(), 3);
}

/// What the runtime does for the module's `dk_settings_put`: the current project takes the value.
fn put(owner: &[u8], value: &[u8]) {
    subject::<Owner, _>(|p| {
        current(p);
        assert_eq!(p.scope_put(owner, b"k", value), 0);
    });
}
fn a(_: &mut Init) {
    put(b"test/ca", b"first");
}
fn a_changed(_: &mut Init) {
    put(b"test/ca", b"second");
}
fn b(_: &mut Init) {
    put(b"test/cb", b"other");
}
/// Refused at the commit, before it could put anything.
fn stray_record(i: &mut Init) {
    i.record(0x7fff, &[0; 8]);
}

fn module(sel: u32, init: fn(&mut Init)) -> Module {
    Module {
        sel,
        keys: KeysCopy::empty,
        groups: &[],
        init,
        dsp: Dsp::default(),
    }
}

impl ServiceFixture for ProjectFixture {
    type Service = Owner;

    fn row() -> &'static ProviderRow {
        file::dk_svc_row()
    }

    fn modules() -> Modules {
        Modules {
            a: module(0, a),
            a_changed: Changed::Module(module(0, a_changed)),
            b: module(1, b),
            refused: module(2, stray_record),
        }
    }

    /// The service's own view that must come back: the current slot (made current by the first look, before any module loads).
    fn state(_: &FakeCore) -> Vec<u32> {
        subject::<Owner, _>(|p| {
            current(p);
            vec![p.slot() as u32]
        })
    }

    fn salt_same() -> &'static [(&'static str, &'static str)] {
        &[
            ("memory", "the service writes no firmware word"),
            ("dsp", "the service has no DSP section"),
            ("settings", "a load writes no setting"),
            (
                "state",
                "the current slot is the same whatever module loads",
            ),
        ]
    }

    /// What stays on purpose: the status word, the bytes in use and a sum of the image.
    fn survives() -> Option<fn(&FakeCore) -> Vec<u32>> {
        Some(|_| {
            subject::<Owner, _>(|p| {
                current(p);
                let used = dkp::head_of(&p.live_image().0).used as usize;
                vec![
                    p.status(),
                    used as u32,
                    p.live_image().0[..used].iter().map(|b| *b as u32).sum(),
                ]
            })
        })
    }

    /// The five hooks are assembler that only writes `DKRT_PROJECT_PENDING` (`dks/src/hooks.s`); the host runs no m68k code, so the entries are empty here, and what the tick does with the
    /// record is the service's own code, tested over the record. Covered by: `tests/service/hook_record.rs` (the offsets the assembler writes are the fields of `Pending`),
    /// `tests/service/{archive,browse,paste,carry}.rs` (the tick takes a slot, a save, a clear or a paste written into the record) and `tests/project.device.test.ts` (the stock
    /// menus run the hooks: slot, save, clear of one project, paste). No run covers `clear_many_exit`: the stock clear of several projects has no device test; only the offsets of its
    /// routine (`hook_record.rs`) and the tick's handling of the clear bits it shares with `clear_one_exit` are tested.
    fn hooks_judged_elsewhere() -> &'static [(&'static str, &'static str)] {
        const WHY: &str = "assembler that only writes DKRT_PROJECT_PENDING, which the tick takes; the host runs no m68k";
        &[
            ("cf.project.hook.slot_set", WHY),
            ("cf.project.hook.save_exit", WHY),
            ("cf.project.hook.clear_one_exit", WHY),
            ("cf.project.hook.clear_many_exit", WHY),
            ("cf.project.hook.paste_exit", WHY),
        ]
    }

    const NONE_STARTS_DIFFERENTLY: Option<&'static str> = Some(
        "import(None) starts named and unbound: a fresh start at run time would bind the firmware's slot byte, which is right only at boot",
    );

    fn change_state(p: &mut Owner) -> bool {
        current(p);
        p.scope_put(b"test/ca", b"k", b"unsaved") == 0
    }
}
