//! What `project` gives the shared suite: three example modules and what the service holds. The service owns no record kind and no pool. A module's input is its settings: with
//! the service loaded the runtime writes them through to the current project (`scope_put`), so the modules below put one value in their `init`, as the runtime does for a
//! `dk_settings_put`. That data is the project's, not the module's: it stays after the module unloads, until the project goes (`survives`). The suite leaves it out of "the state is
//! back at its start" and every other lifecycle check applies; the current slot (`state`) must come back. The module that must be refused makes a record of a kind no service owns,
//! which the loader refuses at the commit.
//!
//! The live job (a project change reloads the modules whose settings changed) is a rule of the service's `install` (tests/service/) and of the runtime's `settings_reload`;
//! the suite has no hot-reload fixture.
use dkrt_service_suite::Work;
use dkrt_service_suite::{
    subject, Changed, FakeCore, Hooks, Init, Module, Modules, ServiceFixture,
};
use dkrt_svc_project::{dkp, Pending, ProjectService};

// the service file's source: its `service!` call is the one place that lists the parts
dkrt_service_suite::service_file!();

#[path = "../host/mod.rs"]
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

/// A clear and a load recorded together: one pass starts the clear and leaves the load waiting.
fn start_work(_: &FakeCore) -> Result<(), &'static str> {
    let mut clear = [0u8; 16];
    clear[1] = 1;
    let asked = Pending {
        slot_val: 3,
        slot_flag: 1,
        clear,
        ..Pending::new()
    };
    host::HOOKS.with(|h| h.put_back(&TestHost, &asked));
    subject::<Owner, _>(|p| p.pass());
    Ok(())
}

impl ServiceFixture for ProjectFixture {
    type Service = Owner;
    const WORK: Work = Work::Outlives(start_work);

    fn modules() -> Modules {
        Modules {
            a: Module::new(0, &[], a),
            a_changed: Changed::Module(Module::new(0, &[], a_changed)),
            b: Module::new(1, &[], b),
            refused: Module::new(2, &[], stray_record),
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

    /// The six hooks are assembler that only writes `DKRT_PROJECT_PENDING` (`dks/src/hooks.s`); the host runs no m68k code, so the entries are empty here, and what the tick does
    /// with the record is the service's own code, tested over the record. Covered by: `tests/service/{archive,browse,paste,carry}.rs` (the tick takes a slot, a save, a clear or a paste written into the record), `packages/patchkit/tests/project_hooks.rs` (the
    /// five routines on the ColdFire core: the record they write and the registers they keep) and `tests/project.device.test.ts` (the stock menus run the hooks).
    fn hooks(h: &mut Hooks) {
        h.elsewhere(
            &[
                "cf.project.hook.slot_set",
                "cf.project.hook.save_entry",
                "cf.project.hook.save_exit",
                "cf.project.hook.clear_one_exit",
                "cf.project.hook.clear_many_exit",
                "cf.project.hook.paste_exit",
            ],
            "assembler that only writes DKRT_PROJECT_PENDING, which the tick takes; the host runs no m68k",
        );
    }

    const NONE_STARTS_DIFFERENTLY: Option<&'static str> = Some(
        "import(None) starts named and unbound: a fresh start at run time would bind the firmware's slot byte, which is right only at boot",
    );

    fn change_state(p: &mut Owner) -> bool {
        current(p);
        p.scope_put(b"test/ca", b"k", b"unsaved") == 0
    }
}
