//! What a service writes for the shared suite: four example modules and what the service holds (`ServiceFixture`). Everything else the suite needs comes from what the service
//! has declared already: its parts from the row of its `service!` call, its kinds, pools, hooks and devices from `dks/module.toml`, the platform tables of a device from the
//! device profile (`service_contract!`).
//!
//! An exception, such as data that outlives a module on purpose, is a method of its own with a reason in its answer. A service with no exception overrides none.
use crate::service_declared::Declared;
use crate::service_hooks::Hooks;
use dkrt_abi::provider::{Provider, ProviderRow};
use dkrt_test_support::contract::{Late, Module, ParkedKnobs, Rows, Work};
use dkrt_test_support::FakeCore;
use std::vec::Vec;

/// (placeholder voice rows, numbers held for absent modules) of a service now.
pub type AbsentRows = fn(&FakeCore) -> (usize, usize);

/// The four modules of a fixture: the suite loads, reloads and refuses them.
pub struct Modules {
    /// A module of the service.
    pub a: Module,
    /// A module with the keys of `a` and other content in every table the service fills (`Changed::Module`): what `a` leaves behind after its unload shows as a difference to what
    /// this leaves. Or, with its reason, that no module can differ from another of the same keys (`Changed::Nothing`, a service whose items are their keys).
    pub a_changed: Changed,
    /// Another module, with other keys and the same shape.
    pub b: Module,
    /// A module the service must refuse at its commit: a record it checks, or a builder call it refuses.
    pub refused: Module,
}

/// The module that is `a` with other content, or why there is none. A service says one of the two: there is no way to say nothing.
pub enum Changed {
    /// A module with the keys of `a` and other content in every table the service fills.
    Module(Module),
    /// No module can differ from another of the same keys, for this reason (a sentence a reviewer reads). The suite then uses `a` again, and knows that no area can differ, so it
    /// does not ask for it.
    Nothing(&'static str),
}

/// A counted pool whose limit the service's own code keeps (the size of an array, say), with the three modules that show which number it keeps.
pub struct HeldPool {
    /// The pool of `module.toml`, whose limit is a number.
    pub pool: &'static str,
    /// A module whose records claim exactly the limit: the service takes it.
    pub full: Module,
    /// A module with other keys than `full`, in another place in the selection, whose records claim exactly the limit: the service takes it after `full` has left, unless
    /// `full` left units behind.
    pub again: Module,
    /// A module whose records claim one more than the limit: the service refuses it.
    pub over: Module,
}

/// How the owner's guard (`DK_SVC_OWNER`) of the service file is reached: the file's start and stop, the closure that holds the owner busy, and the count of calls refused.
/// `service_contract!` makes it from the fixture's `file`.
#[derive(Clone, Copy)]
pub struct OwnerGuard {
    /// The file's start (`dk_svc_start`): the owner exists.
    pub start: fn(),
    /// The file's stop (`dk_svc_stop`).
    pub stop: fn(),
    /// Run the argument inside a part call: `DK_SVC_OWNER.run((), ..)`.
    pub hold: fn(&mut dyn FnMut()),
    /// `DK_SVC_OWNER.refused()`.
    pub refused: fn() -> u32,
}

/// What `service_contract!` reads from the service file the fixture includes (`service_file!`): the row of its `service!` call, which says which parts the service has, and the
/// guard of its owner.
#[derive(Clone, Copy)]
pub struct Wiring {
    pub row: &'static ProviderRow,
    pub owner: OwnerGuard,
}

/// The fixture of a service for `service_contract!`.
pub trait ServiceFixture: 'static {
    /// The owner object of the service (the type of its `service!` call).
    type Service: Provider<FakeCore> + 'static;

    /// The four modules.
    fn modules() -> Modules;

    /// The work of the service that goes on after a call. No default.
    const WORK: Work;

    /// What the service holds, as words, for "the same as before": its tables of owners and ids as its own query functions give them. It may read the service object with
    /// `dkrt_test_support::subject`.
    fn state(core: &FakeCore) -> Vec<u32>;

    /// The tables of the device's image before the first module loads, for a service that binds one at its start (`core.device` is the device).
    fn image(_core: &mut FakeCore) {}

    // ---- exceptions: the defaults are the rule

    /// A word of firmware memory that may hold `value` after a release although the start state holds another: the reason, or `None` when it is a leftover.
    fn kept(_core: &FakeCore, _addr: u32, _value: u32) -> Option<&'static str> {
        None
    }

    /// A word of firmware memory that may hold `value` because the service keeps it for a module that left (`Fixture::parked`): the reason, or `None`.
    fn parked(_core: &FakeCore, _addr: u32, _value: u32) -> Option<&'static str> {
        None
    }

    /// The same for a byte of the DSP state at `offset`.
    fn kept_dsp(_core: &FakeCore, _offset: usize, _value: u8) -> Option<&'static str> {
        None
    }

    /// The areas (`memory`, `dsp`, `settings`, `state`, `survives`) in which loaded `a` and loaded `a_changed` may be equal, each with its reason. Every other area must differ,
    /// or the comparison of a leftover could not see anything there. With no `a_changed` the suite knows the answer and this is not read.
    fn salt_same() -> &'static [(&'static str, &'static str)] {
        &[]
    }

    /// Data that outlives a module's unload on purpose (the project service keeps what modules put into the current project), as words. Left out of every "back at the start"
    /// comparison. Say why where you override it.
    fn survives() -> Option<fn(&FakeCore) -> Vec<u32>> {
        None
    }

    /// The counted pools of `module.toml` that the service never claims at run time (`pool_claim`): the package manager alone judges them when a module loads, or a host test
    /// cannot (`draws_from`, `aggregate = "max"`, no limit of its own), each with the reason. A pool that the suite can judge and that is not listed fails the case; so does a
    /// listed pool that the service does claim, and a name that `module.toml` does not have.
    fn pools_judged_elsewhere() -> &'static [(&'static str, &'static str)] {
        &[]
    }

    /// The counted pools whose limit the service's code keeps as well as `module.toml`, without `pool_claim`. The suite compares the two numbers: it counts what the modules
    /// claim from the records' `claims`, loads `full`, `again` and `over`, and fails when `module.toml` and the code disagree or units stay behind. A service that claims the
    /// pool at run time is not one of these.
    fn pools_held_by_the_service() -> Vec<HeldPool> {
        Vec::new()
    }

    /// The table pools whose full table the service refuses under a name the registry does not give (`E_TABLE_FULL`, `E_PARAM_FULL`, `E_PAGE_FULL`): `(pool, code, reason)`. A pool
    /// that is full answers one of these, or the case fails; an entry that is not a table pool of `module.toml` fails it too.
    fn full_pool_answers() -> &'static [(&'static str, i32, &'static str)] {
        &[]
    }

    /// The service's row tables in statics of its own.
    fn rows() -> Rows {
        Rows::NONE
    }

    /// The link words the DSP reads to run a row: `(window, word, off)`. A release must send the word that turns the row off.
    fn enable() -> &'static [(u32, u32, u32)] {
        &[]
    }

    /// (placeholder voice rows, numbers held for absent modules) now: the service keeps the DSP rows of an absent module (a placeholder) after every unload. `None`: it frees them.
    fn absent_rows() -> Option<AbsentRows> {
        None
    }

    /// What the service does while a module runs that the loader does not do: queue live values for the module's rows.
    fn live() -> Option<fn(&FakeCore)> {
        None
    }

    /// A module the service refuses while it applies the records, after the rows of earlier records were written.
    fn bad_late() -> Option<Late> {
        None
    }

    /// The service's `Records::validate` refuses some records.
    fn rules() -> bool {
        false
    }

    /// The values the user turned on the module's rows, which the service keeps while the module is gone.
    fn parked_knobs() -> Option<ParkedKnobs> {
        None
    }

    /// Why `import(None)` does not give the state of a fresh copy, when the service decides otherwise.
    const NONE_STARTS_DIFFERENTLY: Option<&'static str> = None;

    /// The driver does what the lifecycle does after a module's `detach`: vacate the rows the module leased.
    const VACATES_ON_DETACH: bool = false;

    /// Change the state the service carries over a reload, on the old copy: `true` when it did.
    fn change_state(_: &mut Self::Service) -> bool {
        false
    }

    // ---- parameters

    /// The parameters module `a` declares. A service whose row has the parameter store part says them: the parameter cases hold the store to this.
    fn parameters() -> Vec<Declared> {
        Vec::new()
    }

    /// A track on which module `a` has no parameter (another machine is on it); `None`: every track has them.
    fn absent_track() -> Option<u32> {
        None
    }

    /// Put the machine of module `a` on the tracks of the made firmware (`FakeCore::track_types`), for a service whose parameters are there only on some tracks. Called after
    /// each load of `a` by the parameter cases.
    fn tracks(_: &FakeCore) {}

    // ---- hooks

    /// What the fixture says of each `[[hook]]` of `dks/module.toml` that is for the device: `h.fire(name, || ..)` calls its entry once with arguments that make it do its work,
    /// or `h.elsewhere(&[names], reason)` for entries in assembler that the host cannot run, with the tests that cover them. A hook that the fixture says neither way fails the
    /// case and names what to add; so does a name that `module.toml` does not have.
    fn hooks(_: &mut Hooks) {}
}

/// A module of a service whose records are one big-endian key word each: the records of kind `$kind` with the keys `$key`, listed in the header table as a group of the kind.
/// `sel` is the module's place in the selection. Most services' example modules are this shape; a service with another body writes its own `Module`.
#[macro_export]
macro_rules! key_module {
    ($sel:expr, $kind:expr, [$($key:expr),* $(,)?]) => {
        $crate::Module {
            sel: $sel,
            keys: $crate::KeysCopy::empty,
            groups: &[($kind, &[$($key),*])],
            init: |i| {
                $(i.record($kind, &($key as u32).to_be_bytes());)*
            },
            dsp: $crate::Dsp::default(),
        }
    };
}

/// Include the service file in the fixture, as `pub mod file`: the one place that says which code the suite runs. Its `service!` call gives the row and the owner's guard, and
/// `service_contract!` reads them from `fixture::file`. For `tests/fixture/mod.rs`: the path is the service's own `dks/src/lib.rs`.
///
/// The file has its own cargo workspace, so it is compiled into the test by path instead of being a dependency. A module of the file that is not `pub` cannot be reached from the
/// test crate: make it `pub mod` (the file is a card file, its modules are not an API).
#[macro_export]
macro_rules! service_file {
    () => {
        #[allow(dead_code, clippy::missing_safety_doc)]
        #[path = "../../dks/src/lib.rs"]
        pub mod file;
    };
}
