//! What a service gives the suite (the old entry): [`Fixture`] and the structs of its exceptions.
use super::*;

/// Whether `leaves_no_residue` may skip "loaded A and a2 differ": only a fixture that declares itself `stateless` and names every area as equal (a service with no state of
/// its own). Every other service keeps the full assertion, whatever its `salt_same` lists.
pub fn excuses_equal_loads(stateless: bool, salt_same: &[(&str, &str)]) -> bool {
    stateless
        && ["memory", "dsp", "settings", "state"]
            .iter()
            .all(|area| salt_same.iter().any(|(a, _)| a == area))
}

/// The tag of a memory word in a snapshot that held a pointer into the owner object: `OWNER_PTR_TAG | offset in the object` (`Driver::owner`).
pub const OWNER_PTR_TAG: u32 = 0xc0de_0000;

/// A word of the firmware's memory as a snapshot holds it: owner-relative (`OWNER_PTR_TAG | offset`) exactly when the map says it is an address inside the owner object (`owner`, the
/// device addresses the map placed it at); every other word is a value, whatever its bits are. The addresses are the map's, never a truncated host pointer, so a value cannot pass for
/// a pointer by the width of its bits.
pub(super) fn resolve_word(owner: Option<&core::ops::Range<u32>>, v: u32) -> u32 {
    match owner {
        Some(r) if r.contains(&v) => OWNER_PTR_TAG | (v - r.start),
        _ => v,
    }
}

impl Fixture {
    /// The `name_hash` of the service that owns `kinds` (the head of each of its records names it); 0 for a service with no kind.
    pub fn service(&self) -> u32 {
        self.service
    }
}

/// What a service gives the suite: the profile, the kinds it owns (`[[service.record]]`), the image tables its core has, its modules and a view of its own state.
pub struct Fixture {
    pub name: &'static str,
    /// The device id of the profile (`dkrt_abi::profiles::ALL`).
    pub device: u32,
    /// The `name_hash` of the service under test (`dkrt_sdk::records::SERVICE_*`): the service of `kinds`, which are local to it. 0 for a service with no kind.
    pub service: u32,
    /// The record kinds of `[[service.record]]` of the service, local to it: (kind, whole record length).
    pub kinds: &'static [(u32, u32)],
    /// The image's tables of the profile (`info_tables`, `host`), set before the first module loads.
    pub image: fn(&mut FakeCore),
    /// What the service keeps that the firmware memory does not show (its tables of owners and ids), as words: its own query functions.
    pub state: fn(&FakeCore) -> Vec<u32>,
    /// Module A and module B: different keys, the same shape.
    pub a: Module,
    pub b: Module,
    /// A module with the keys of `A` and other content in every table the service fills (names, defaults, DSP fields): what `A` leaves behind after its unload shows
    /// as a difference to what `a2` leaves.
    pub a2: Module,
    /// The link words the DSP reads to run a row (`(window, word, off)`: the pc of an effect row, the type of a voice row, and the value that turns the row off): a
    /// release must send the word that turns the row off. The words other than these are the content of a row, which stays in the DSP memory until the next module's row overwrites it.
    pub enable: &'static [(u32, u32, u32)],
    /// The service keeps the DSP rows of an absent module (a placeholder: the row's link word stays on, the row is disabled by other means), after every unload and not only
    /// during a reload (docs/plans/extension-model.md E5d), so a load takes the same row over; `false`: it frees them at the unload and the load takes a free row again. The
    /// `enable` words show which. A service with `true` also names the parked bytes of the DSP state in `kept_dsp`; the cases that compare rows by position skip what the parked rows move.
    pub parks_rows: bool,
    /// `(core, address, value)`: whether a word of firmware memory may hold `value` after a release although the start state holds another (the service's documented
    /// free values, such as the empty string a released row points to). The value is part of the question: a word that holds anything else, such as the value `A`
    /// wrote, is a leftover.
    pub kept: fn(&FakeCore, u32, u32) -> bool,
    /// `(core, address, value)`: whether a word may hold `value` because the service keeps it for a module that left (the row has no module now). Unlike `kept` it is asked
    /// where two states are compared: a neighbour's state after `A`'s unload, and what `A` and `a2` leave. A word that shares bytes with a module that is there must be
    /// refused unless those bytes are that module's.
    pub parked: fn(&FakeCore, u32, u32) -> bool,
    /// The same for the DSP state: `(byte offset in DspState, value)` pairs a release leaves other than at the start, on purpose. Each entry has a reason in the fixture.
    pub kept_dsp: fn(&FakeCore, usize, u8) -> bool,
    /// The service's row tables (`Rows`), snapshotted with the DSP state and compared the same way.
    pub rows: Rows,
    /// (placeholder voice rows, numbers the service holds for absent modules) now, for a service with `parks_rows` (`None` otherwise). A placeholder row exists only for a held
    /// number, so every snapshot checks `rows <= held`; the cases that unload a module check that its rows are there.
    pub absent_rows: Option<fn(&FakeCore) -> (usize, usize)>,
    /// What the service does while a module runs that the loader does not do: queue live values for the module's rows, as a knob turn does (`None`: the service
    /// queues none). `leaves_no_residue` calls it with the module loaded, so a release that leaves a value queued on the link shows.
    pub live: Option<fn(&FakeCore)>,
    /// The areas (`memory`, `dsp`, `settings`, `state`, and `survives` when the fixture has it) in which loaded `A` and loaded `a2` may be equal, each with its reason. Every other area must differ, or the
    /// comparison of `leaves_no_residue` cannot see a leftover there.
    pub salt_same: &'static [(&'static str, &'static str)],
    /// The service declares it has no state of its own (the `local-ping` test service): with every area in `salt_same`, `leaves_no_residue` does not ask that loaded A and loaded a2
    /// differ. `false` for every service with state.
    pub stateless: bool,
    /// The service's data that outlives a module's unload on purpose (the project service keeps what modules put into the current project: it is the project's, not the
    /// module's), as words, `None` when the service keeps none. It is left out of every "back at the start" comparison and is the area `survives` when `A` and `a2` are
    /// compared (the area `state` is `Fixture::state` alone), so a module that fills it makes the two differ. Each use has its reason in the fixture.
    pub survives: Option<fn(&FakeCore) -> Vec<u32>>,
    /// A module the service must refuse at its commit (a record it checks, or a builder call it refuses).
    pub bad: Module,
    /// A module the service refuses while it applies the records, after the rows of earlier records were written (`None`: the service has no such path; its
    /// `check` covers every limit its `apply` has).
    pub bad_late: Option<Late>,
    /// The service's `validate_records` refuses some records (its `Records::validate` is not the default): `validates_its_fixtures_records` then also checks that it refuses a fixture record whose body is one byte short.
    pub rules: bool,
    /// The values the user turned on the module's rows, which the service keeps while the module is gone (`None`: the service keeps none). `parked_values_belong_to_the_module_and_kit_that_left` .
    pub parked_knobs: Option<ParkedKnobs>,
}

/// What `parked_values_belong_to_the_module_and_kit_that_left` needs, shaped like the fx service's knob values (`None` for a service that parks none): the firmware keeps the user's value of a module's row in a kit object (the
/// effect's knob array in the live kit), the service parks it when the module unloads for a reload and puts it back when the same module loads into the row again, and only while no kit
/// was loaded or initialised since (the firmware's kit-load hook counts them). The hooks give the case a live kit, the value of the first row's first knob, and a kit load.
#[derive(Clone, Copy)]
pub struct ParkedKnobs {
    /// Adds the live kit to the image after `Fixture::image` (the cell that holds the kit pointer).
    pub image: fn(&mut FakeCore),
    /// Makes kit `n` (0 or 1) the live kit: the two kits have other pointers.
    pub kit: fn(&FakeCore, u32),
    /// The stored value of the loaded module's first row in the live kit, and its write (the user's knob turn).
    pub get: fn(&FakeCore) -> i32,
    pub set: fn(&FakeCore, i32),
    /// A kit load ran in the firmware (what the firmware's kit hook counts), and its undo for the next test.
    pub kit_loaded: fn(&FakeCore),
    pub kit_reset: fn(),
}

/// A refusal during apply and its reference.
pub struct Late {
    /// The module the service refuses while it applies its records.
    pub bad: Module,
    /// A module that claims the same DSP rows and writes the same rows as `bad` before its refusal, and loads: its unload is what the undo of `bad` must equal.
    pub same_but_ok: Module,
    /// Whether the module also fits beside module B (the DSP rows it claims are free with B loaded). The suite runs the refusal beside B too then.
    pub beside_b: bool,
}
