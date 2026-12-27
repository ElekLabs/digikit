//! The seam between fx and the project service: what fx keeps in the part of the project and what it gives the kits, over a fake of the project service (`ProjectLink`) and the fake core's memory.
//! The rules of the values themselves are unit tests beside the code (`src/knobs/row_values/tests.rs`); here the glue runs: the registration, the events, the kits' arrays and the notices.
mod declared_effect;
mod fixture;
use core::cell::{Cell, RefCell};
use core::ptr::{addr_of_mut, write_volatile};
use declared_effect::{all_entries, effect_module};
use dkrt_abi::mem::FwMem;
use dkrt_abi::profiles::DT2;
use dkrt_sdk::proto::{E_SET_FULL, E_SET_OFF};
use dkrt_sdk::{logk, E_NOT_FOUND};
use dkrt_svc_fx::image::{self, KitAnchors};
use dkrt_svc_fx::knobs::{part_event, ProjectLink, BEFORE_FREEZE, INSTALLED};
use dkrt_test_support::contract::{locked, Fixture, Lifecycle};
use dkrt_test_support::{FakeCore, Provided, ServiceCall};
#[allow(unused_imports)]
pub use fixture::file::DK_SVC_OWNER;
use fixture::probe::*;
use fixture::*;

const PROJECT_CELL: u32 = 0x7100;
const PROJECT: u32 = 0x7200;
const DATA: u32 = 0x4010_0000;
const KIT_BASE: u32 = 0x100;
/// Odd, as the Digitone II's: a halfword of a kit is read and written a byte at a time.
const STRIDE: u32 = 0x101;

/// The project service as fx sees it: one part, a room of `cap` bytes, and what fx asked.
struct FakeProject {
    part: RefCell<Vec<u8>>,
    current: Cell<bool>,
    cap: Cell<usize>,
    /// How often fx registered, and the reserve it last asked for.
    registers: Cell<u32>,
    reserve: Cell<u32>,
    refuse_register: Cell<Option<i32>>,
    /// Module code that is `init` runs: the project service takes a registration only there (`ModuleCallback::capture`), as on the device (E_CONTEXT otherwise).
    in_init: Cell<bool>,
}

impl FakeProject {
    fn new() -> &'static FakeProject {
        Box::leak(Box::new(FakeProject {
            part: RefCell::new(Vec::new()),
            current: Cell::new(true),
            cap: Cell::new(16 * 1024),
            registers: Cell::new(0),
            reserve: Cell::new(0),
            refuse_register: Cell::new(None),
            in_init: Cell::new(false),
        }))
    }
    fn bytes_now(&self) -> Vec<u8> {
        self.part.borrow().clone()
    }
    fn set(&self, bytes: &[u8]) {
        *self.part.borrow_mut() = bytes.to_vec();
    }
}

impl ProjectLink for FakeProject {
    fn register(&self, _tag: u32) -> i32 {
        if !self.in_init.get() {
            return dkrt_sdk::E_CONTEXT;
        }
        match self.refuse_register.get() {
            Some(status) => status,
            None => {
                self.registers.set(self.registers.get() + 1);
                // as the project service: a registration makes `installed` due when a project is current
                if self.current.get() {
                    unsafe { part_event(core::ptr::null_mut(), INSTALLED) };
                }
                0
            }
        }
    }
    fn reserve(&self, _tag: u32, bytes: u32) -> i32 {
        self.reserve.set(bytes);
        0
    }
    fn bytes(&self, _tag: u32) -> Result<&[u8], i32> {
        if !self.current.get() {
            return Err(E_SET_OFF);
        }
        // SAFETY: valid until the next call, as the real service's pointer
        Ok(unsafe { (*self.part.as_ptr()).as_slice() })
    }
    fn splice(&self, _tag: u32, at: usize, remove: usize, insert: usize) -> Result<*mut u8, i32> {
        if !self.current.get() {
            return Err(E_SET_OFF);
        }
        let mut part = self.part.borrow_mut();
        if part.len() - remove + insert > self.cap.get() {
            return Err(E_SET_FULL);
        }
        part.splice(at..at + remove, vec![0; insert]);
        // SAFETY: `at` is inside the part
        Ok(unsafe { part.as_mut_ptr().add(at) })
    }
    fn kit_anchors(&self) -> KitAnchors {
        KitAnchors {
            base: KIT_BASE,
            stride: STRIDE,
            project_ptr: PROJECT_CELL,
        }
    }
}

/// The address of word `w` of effect row `row` in kit `kit` (the test device's value index of a word is `8 * row + w`, its array at +0x14).
fn word_at(kit: u32, row: u32, w: u32) -> u32 {
    DATA + KIT_BASE + kit * STRIDE + 0x14 + 2 * (8 * row + w)
}

fn word(core: &FakeCore, kit: u32, row: u32, w: u32) -> i32 {
    unsafe { core.rd16(word_at(kit, row, w)) }
}

fn set_word(core: &FakeCore, kit: u32, row: u32, w: u32, v: i32) {
    unsafe { core.wr16(word_at(kit, row, w), v) }
}

fn kit_image(core: &mut FakeCore) {
    image_with_kit(core);
    unsafe {
        core.wr(PROJECT_CELL, PROJECT);
        core.wr(PROJECT + 0x10, DATA);
        // the live kit is kit 0
        core.wr(KIT_CELL, DATA + KIT_BASE);
    }
}

/// The hook of the stock loader: it notes that kit `k` was loaded in place.
fn loader_ran_on(k: usize) {
    // SAFETY: the test holds the lock of the suite
    unsafe {
        let at = addr_of_mut!(image::DKRT_FXP_KITS) as *mut u8;
        let b = at.add(k / 8);
        write_volatile(b, *b | 1 << (k % 8));
    }
}

fn logged(core: &FakeCore, reason: u32) -> usize {
    core.calls()
        .iter()
        .filter(|c| matches!(c, ServiceCall::Log { kind, args, .. } if *kind == logk::FX_PART && args[0] == reason))
        .count()
}

/// The `reason` words of the log kind `FX_PART`.
const FULL: u32 = 1;
const UNREADABLE: u32 = 3;
const REFUSED: u32 = 4;

struct Run {
    /// What the registration in `init` answered.
    status: i32,
    f: &'static Fixture,
    l: Lifecycle<'static, Provided<FxRecipe>>,
    project: &'static FakeProject,
}

fn run(f: &'static Fixture) -> Run {
    run_with(f, FakeProject::new())
}

fn run_with(f: &'static Fixture, project: &'static FakeProject) -> Run {
    let l = Lifecycle::<Provided<FxRecipe>>::new(f);
    // the file's `init`: the part is registered here, and nowhere else
    project.in_init.set(true);
    let status = l
        .driver
        .with_instance(|fx| fx.use_project(&l.core, project));
    project.in_init.set(false);
    Run {
        f,
        l,
        project,
        status,
    }
}

impl Run {
    fn tell(&self, event: u32) {
        unsafe { part_event(core::ptr::null_mut(), event) };
        pass(&self.l);
    }
}

fn fixture_with_project() -> &'static Fixture {
    let mut f = fixture(DT2.id);
    f.image = kit_image;
    Box::leak(Box::new(f))
}

/// The user flow: the knob values of an effect survive a save and a load. Turn a knob in a kit, save (the project service's event before the freeze), change to another project, come
/// back to the saved image: the kit holds the turned value again, and the other project's kits hold the defaults.
#[test]
fn knob_values_survive_a_save_and_a_change_of_project_and_back() {
    let _g = locked();
    let r = run(fixture_with_project());
    pass(&r.l);
    assert_eq!(r.project.registers.get(), 1);
    assert_eq!(
        r.project.reserve.get(),
        0,
        "no reserve before an effect is placed"
    );
    assert_eq!(r.l.load(0, &r.f.a2), dkrt_sdk::OK);
    let default = word(&r.l.core, 0, 0, 0);
    assert!(
        (0..=128).all(|k| word(&r.l.core, k, 0, 0) == default),
        "every kit and the scratch kit hold the defaults"
    );
    set_word(&r.l.core, 5, 0, 0, 0x1234);
    r.tell(BEFORE_FREEZE);
    let saved = r.project.bytes_now();
    assert!(!saved.is_empty(), "the part holds the entry");
    assert_eq!(
        r.project.reserve.get(),
        2327,
        "one full entry and the version byte are kept free for the placed effect"
    );
    // another project: its part holds nothing of ours
    r.project.set(&[]);
    r.tell(INSTALLED);
    assert_eq!(word(&r.l.core, 5, 0, 0), default);
    // back to the saved image
    r.project.set(&saved);
    r.tell(INSTALLED);
    assert_eq!(word(&r.l.core, 5, 0, 0), 0x1234);
    assert_eq!(word(&r.l.core, 4, 0, 0), default);
    r.l.unload(0);
}

/// A signed knob's value is a raw halfword whose default, 0x4000, is its zero: a value on either side of it goes through the part and back unchanged.
#[test]
fn a_signed_knobs_values_either_side_of_its_middle_go_through_the_part_unchanged() {
    let _g = locked();
    let r = run(fixture_with_project());
    pass(&r.l);
    assert_eq!(r.l.load(0, &r.f.a2), dkrt_sdk::OK);
    for (kit, raw) in [(5, 0x1800), (6, 0x6800)] {
        set_word(&r.l.core, kit, 0, 0, raw);
    }
    r.tell(BEFORE_FREEZE);
    let saved = r.project.bytes_now();
    r.project.set(&[]);
    r.tell(INSTALLED);
    r.project.set(&saved);
    r.tell(INSTALLED);
    assert_eq!(word(&r.l.core, 5, 0, 0), 0x1800);
    assert_eq!(word(&r.l.core, 6, 0, 0), 0x6800);
    r.l.unload(0);
}

/// The undo of a paste and Reload kit: the stock loader runs in place on a kit and does not write our words; the next pass gives the kit the values of the saved image.
#[test]
fn a_kit_the_stock_loader_ran_on_gets_the_saved_values_back() {
    let _g = locked();
    let r = run(fixture_with_project());
    pass(&r.l);
    assert_eq!(r.l.load(0, &r.f.a2), dkrt_sdk::OK);
    set_word(&r.l.core, 5, 0, 0, 0x1234);
    r.tell(BEFORE_FREEZE);
    // a paste copies a kit over kit 5 (our words with it); the undo runs the loader in place
    set_word(&r.l.core, 5, 0, 0, 0x2222);
    loader_ran_on(5);
    pass(&r.l);
    assert_eq!(word(&r.l.core, 5, 0, 0), 0x1234, "the saved value is back");
    pass(&r.l);
    set_word(&r.l.core, 5, 0, 0, 0x3333);
    pass(&r.l);
    assert_eq!(
        word(&r.l.core, 5, 0, 0),
        0x3333,
        "the set is empty: a later edit is left alone"
    );
    r.l.unload(0);
}

/// A project that has no room refuses the part: the part keeps its last bytes, the user is told (a log event with the effect's identity), and nothing panics, at any answer of the window.
#[test]
fn a_part_that_does_not_fit_keeps_its_last_bytes_and_is_reported() {
    let _g = locked();
    let r = run(fixture_with_project());
    pass(&r.l);
    assert_eq!(r.l.load(0, &r.f.a2), dkrt_sdk::OK);
    r.tell(BEFORE_FREEZE);
    let before = r.project.bytes_now();
    r.project.cap.set(before.len());
    set_word(&r.l.core, 9, 0, 0, 0x1111);
    r.tell(BEFORE_FREEZE);
    assert_eq!(r.project.bytes_now(), before);
    assert_eq!(logged(&r.l.core, FULL), 1);
    r.tell(BEFORE_FREEZE);
    assert_eq!(
        logged(&r.l.core, FULL),
        1,
        "the same refusal is not told again at the next save"
    );
    // room again: the save succeeds, and a later refusal is told anew
    r.project.cap.set(16 * 1024);
    r.tell(BEFORE_FREEZE);
    assert_ne!(r.project.bytes_now(), before);
    r.project.cap.set(r.project.bytes_now().len());
    set_word(&r.l.core, 11, 0, 0, 0x2222);
    r.tell(BEFORE_FREEZE);
    assert_eq!(logged(&r.l.core, FULL), 2);
    // no project is current: every call answers "off"; the pass changes nothing and does not panic
    let now = r.project.bytes_now();
    r.project.current.set(false);
    r.tell(BEFORE_FREEZE);
    r.tell(INSTALLED);
    assert_eq!(r.project.bytes_now(), now);
    r.l.unload(0);
}

/// A part that is not one this code reads (a newer version, or damaged) is kept as it is: the kits get the defaults and the user is told once.
#[test]
fn a_part_of_another_version_is_ignored_and_kept() {
    let _g = locked();
    let r = run(fixture_with_project());
    pass(&r.l);
    assert_eq!(r.l.load(0, &r.f.a2), dkrt_sdk::OK);
    let default = word(&r.l.core, 0, 0, 0);
    set_word(&r.l.core, 3, 0, 0, 0x1234);
    let foreign = [9u8, 1, 2, 3];
    r.project.set(&foreign);
    r.tell(INSTALLED);
    assert_eq!(word(&r.l.core, 3, 0, 0), default);
    assert_eq!(logged(&r.l.core, UNREADABLE), 1);
    r.tell(BEFORE_FREEZE);
    r.tell(BEFORE_FREEZE);
    assert_eq!(
        logged(&r.l.core, UNREADABLE),
        1,
        "a save that finds the same part says nothing again"
    );
    assert_eq!(r.project.bytes_now(), foreign);
    r.l.unload(0);
}

/// The project service refuses the registration in `init`: the start is refused with its status (the file is not started, so nothing is kept in any project), and the log names it.
#[test]
fn a_refused_registration_fails_the_start_and_is_logged() {
    let _g = locked();
    let project = FakeProject::new();
    project.refuse_register.set(Some(E_NOT_FOUND));
    let r = run_with(fixture_with_project(), project);
    assert_eq!(r.status, E_NOT_FOUND);
    assert_eq!(logged(&r.l.core, REFUSED), 1);
    assert_eq!(r.project.registers.get(), 0);
}

/// At a boot the effect arrives before the firmware has made the project: the kits cannot be reached. The values come at the first pass that can reach them, with no event of the project service.
#[test]
fn an_effect_that_arrives_before_the_project_exists_gets_its_values_when_it_does() {
    let _g = locked();
    let r = run(fixture_with_project());
    unsafe { r.l.core.wr(PROJECT_CELL, 0) };
    pass(&r.l);
    assert_eq!(r.l.load(0, &r.f.a2), dkrt_sdk::OK);
    pass(&r.l);
    assert_eq!(word(&r.l.core, 5, 0, 0), 0, "no kit was touched");
    unsafe { r.l.core.wr(PROJECT_CELL, PROJECT) };
    pass(&r.l);
    let default = word(&r.l.core, 0, 0, 0);
    assert_ne!(default, 0);
    assert!((0..=128).all(|k| word(&r.l.core, k, 0, 0) == default));
    assert_eq!(r.project.reserve.get(), 2327);
    r.l.unload(0);
}

/// A change of the reserve is not a registration: a knob turned in a kit survives the arrival of a second effect and the leaving of the first, which is what a re-registration (an `installed`
/// event that gives every kit the saved bytes) would have lost.
#[test]
fn a_second_effect_and_the_leaving_of_the_first_lose_no_value() {
    let _g = locked();
    let r = run(fixture_with_project());
    pass(&r.l);
    assert_eq!(r.l.load(0, &r.f.a), dkrt_sdk::OK);
    pass(&r.l);
    set_word(&r.l.core, 5, 0, 0, 0x1234);
    assert_eq!(r.l.load(1, &r.f.b), dkrt_sdk::OK);
    pass(&r.l);
    assert_eq!(r.project.reserve.get(), 2 * 2326 + 1, "the reserve follows");
    r.l.unload(0);
    pass(&r.l);
    assert_eq!(r.project.registers.get(), 1, "registered once");
    assert_eq!(
        word(&r.l.core, 5, 0, 0),
        0x1234,
        "the parked values stay in the kit"
    );
    // the part gets them at the next save, and the effect finds them when it returns
    r.tell(BEFORE_FREEZE);
    assert_eq!(r.l.load(0, &r.f.a), dkrt_sdk::OK);
    assert_eq!(word(&r.l.core, 5, 0, 0), 0x1234);
    r.l.unload(1);
    r.l.unload(0);
}

/// The events of the project service wait while the kits cannot be reached (the firmware has made no project): nothing is lost to a pass that could not work them off.
#[test]
fn an_event_that_cannot_be_worked_off_waits() {
    let _g = locked();
    let r = run(fixture_with_project());
    pass(&r.l);
    assert_eq!(r.l.load(0, &r.f.a2), dkrt_sdk::OK);
    set_word(&r.l.core, 5, 0, 0, 0x1234);
    r.tell(BEFORE_FREEZE);
    let saved = r.project.bytes_now();
    set_word(&r.l.core, 5, 0, 0, 0x2222);
    unsafe { r.l.core.wr(PROJECT_CELL, 0) };
    r.project.set(&saved);
    r.tell(INSTALLED);
    r.tell(BEFORE_FREEZE);
    unsafe { r.l.core.wr(PROJECT_CELL, PROJECT) };
    pass(&r.l);
    assert_eq!(
        word(&r.l.core, 5, 0, 0),
        0x1234,
        "the install waited for the kits"
    );
    r.l.unload(0);
}

/// The file goes (a reload of fx, or of the project service): the values of every row go into the part first, or the next start would install the older bytes over them.
#[test]
fn stopping_the_service_keeps_the_values_not_yet_saved() {
    let _g = locked();
    let r = run(fixture_with_project());
    pass(&r.l);
    assert_eq!(r.l.load(0, &r.f.a2), dkrt_sdk::OK);
    set_word(&r.l.core, 5, 0, 0, 0x1234);
    assert!(r.project.bytes_now().is_empty());
    r.l.driver.with_instance(|fx| {
        <dkrt_svc_fx::fx::Fx as dkrt_abi::provider::Provider<FakeCore>>::stop(fx, &r.l.core)
    });
    assert!(
        !r.project.bytes_now().is_empty(),
        "the turned value is in the part"
    );
    r.l.unload(0);
}

/// We never change a stock value: every halfword of a kit's array that is not a word of a placed effect stays as it was, in all 129 kits, through an install, a save, a reload of every kit
/// and the stop of the service. (The test device has 71 halfwords in an array; row 0 owns the first eight.)
#[test]
fn every_word_of_the_array_that_is_not_ours_stays_as_it_was() {
    let _g = locked();
    let r = run(fixture_with_project());
    pass(&r.l);
    assert_eq!(r.l.load(0, &r.f.a2), dkrt_sdk::OK);
    let sentinel = |kit: u32, i: u32| 0x1000 + (kit * 71 + i) as i32 % 0x6000;
    let theirs = |i: u32| !(0..8).contains(&i);
    let at = |kit: u32, i: u32| word_at(kit, 0, 0) + 2 * i;
    for kit in 0..=128 {
        for i in (0..71).filter(|i| theirs(*i)) {
            unsafe { r.l.core.wr16(at(kit, i), sentinel(kit, i)) };
        }
    }
    set_word(&r.l.core, 5, 0, 0, 0x1234);
    r.tell(BEFORE_FREEZE);
    r.tell(INSTALLED);
    for k in 0..=128 {
        loader_ran_on(k);
    }
    pass(&r.l);
    set_word(&r.l.core, 7, 0, 3, 0x4321);
    r.l.driver.with_instance(|fx| {
        <dkrt_svc_fx::fx::Fx as dkrt_abi::provider::Provider<FakeCore>>::stop(fx, &r.l.core)
    });
    for kit in 0..=128 {
        for i in (0..71).filter(|i| theirs(*i)) {
            assert_eq!(
                unsafe { r.l.core.rd16(at(kit, i)) },
                sentinel(kit, i),
                "kit {kit}, array index {i}"
            );
        }
    }
    r.l.unload(0);
}

/// A reload of fx, or of the project service (which takes fx down first and up after it): the old file goes with the values not yet saved in the part, and the new one registers once and
/// finds them there. The kits of the new run start at the defaults, as the part is all it can have.
#[test]
fn a_reload_takes_fx_down_and_up_and_the_new_file_finds_the_values() {
    let _g = locked();
    let project = FakeProject::new();
    let f = fixture_with_project();
    {
        let old = run_with(f, project);
        pass(&old.l);
        assert_eq!(old.l.load(0, &old.f.a2), dkrt_sdk::OK);
        set_word(&old.l.core, 5, 0, 0, 0x1234);
        old.l.driver.with_instance(|fx| {
            <dkrt_svc_fx::fx::Fx as dkrt_abi::provider::Provider<FakeCore>>::stop(fx, &old.l.core)
        });
        old.l.unload(0);
    }
    let new = run_with(f, project);
    pass(&new.l);
    assert_eq!(
        new.project.registers.get(),
        2,
        "one registration for each file"
    );
    assert_eq!(new.l.load(0, &new.f.a2), dkrt_sdk::OK);
    pass(&new.l);
    assert_eq!(word(&new.l.core, 5, 0, 0), 0x1234, "the value is back");
    assert_eq!(
        word(&new.l.core, 6, 0, 0),
        word(&new.l.core, 7, 0, 0),
        "the other kits hold the defaults"
    );
    new.l.unload(0);
}

/// The part fx saved for the effect `ALL` while its module declared it by builder calls (fx 0.10.0), captured from that code: MIX and the seven knobs in kit 5 hold
/// `0x0100 + 0x111 * word`; kit 6 turns only words 1, 4 and 7, to one more than that.
const SAVED_BY_CALLS: [u8; 49] = [
    1, 128, 146, 24, 54, 255, 2, 50, 0, 64, 0, 79, 96, 2, 171, 0, 0, 127, 0, 31, 192, 32, 0, 5,
    255, 1, 0, 2, 17, 3, 34, 4, 51, 5, 68, 6, 85, 7, 102, 8, 119, 6, 146, 2, 18, 5, 69, 8, 120,
];

/// The part keeps a knob's value by the place of its word (`known` and the `mask` bits of an entry), so the order of an effect's declared knobs is the order of its words: a
/// project saved while the effect was declared by builder calls gives each knob and MIX its value now that the module declares it.
#[test]
fn a_project_saved_with_the_builder_effect_gives_its_values_to_the_same_effect_declared() {
    let _g = locked();
    // a value of its own for every word, in two kits; the second turns only some knobs, so its entry holds only their places
    let turned = |w: u32| 0x0100 + 0x111 * w as i32;
    let some = [1u32, 4, 7];
    let r = run(fixture_with_project());
    r.project.set(&SAVED_BY_CALLS);
    pass(&r.l);
    assert_eq!(r.l.load(0, &effect_module(all_entries)), dkrt_sdk::OK);
    r.tell(INSTALLED);
    // a kit nothing turned; not the live kit, where this image's send amounts overlap the values
    let default = |w| word(&r.l.core, 1, 0, w);
    for w in 0..8 {
        assert_eq!(word(&r.l.core, 5, 0, w), turned(w), "word {w} of kit 5");
        let kit_6 = if some.contains(&w) {
            turned(w) + 1
        } else {
            default(w)
        };
        assert_eq!(word(&r.l.core, 6, 0, w), kit_6, "word {w} of kit 6");
    }
    // the live kit holds that send amount over word 0: given its default back, so the save is of the same values
    set_word(&r.l.core, 0, 0, 0, default(0));
    r.tell(BEFORE_FREEZE);
    assert_eq!(
        r.project.bytes_now(),
        SAVED_BY_CALLS,
        "and it saves the same bytes"
    );
    r.l.unload(0);
}
