//! The seam between fx and the project service: what fx keeps in the part of the project and what it gives the kits, over a fake of the project service (`ProjectLink`) and the fake core's memory.
//! The rules of the values themselves are unit tests beside the code (`src/knobs/row_values/tests.rs`); here the glue runs: the registration, the events, the kits' arrays and the notices.
mod fixture;
use core::cell::{Cell, RefCell};
use core::ptr::{addr_of_mut, write_volatile};
use dkrt_abi::mem::FwMem;
use dkrt_abi::profiles::DT2;
use dkrt_sdk::proto::{E_SET_FULL, E_SET_OFF};
use dkrt_sdk::{logk, E_NOT_FOUND};
use dkrt_svc_fx::image::{self, KitAnchors};
use dkrt_svc_fx::knobs::{part_event, ProjectLink, BEFORE_FREEZE, INSTALLED};
use dkrt_test_support::contract::{locked, Fixture, Lifecycle};
use dkrt_test_support::{FakeCore, Provided, ServiceCall};
#[allow(unused_imports)]
pub use fixture::file::{builder, DK_SVC_OWNER};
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
    registered: Cell<Option<(u32, u32)>>,
    refuse_register: Cell<Option<i32>>,
}

impl FakeProject {
    fn new() -> &'static FakeProject {
        Box::leak(Box::new(FakeProject {
            part: RefCell::new(Vec::new()),
            current: Cell::new(true),
            cap: Cell::new(16 * 1024),
            registered: Cell::new(None),
            refuse_register: Cell::new(None),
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
    fn register(&self, tag: u32, reserve: u32) -> i32 {
        match self.refuse_register.get() {
            Some(status) => status,
            None => {
                self.registered.set(Some((tag, reserve)));
                0
            }
        }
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

fn logged(core: &FakeCore, kind: u16) -> usize {
    core.calls()
        .iter()
        .filter(|c| matches!(c, ServiceCall::Log { kind: k, .. } if *k == kind))
        .count()
}

struct Run {
    f: &'static Fixture,
    l: Lifecycle<'static, Provided<FxRecipe>>,
    project: &'static FakeProject,
}

fn run(f: &'static Fixture) -> Run {
    let l = Lifecycle::<Provided<FxRecipe>>::new(f);
    let project = FakeProject::new();
    l.driver.with_instance(|fx| fx.use_project(project));
    Run { f, l, project }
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
    assert_eq!(
        r.project.registered.get(),
        Some((3, 0)),
        "registered with no reserve before an effect is placed"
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
        r.project.registered.get(),
        Some((3, 2327)),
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
    assert_eq!(logged(&r.l.core, logk::FX_VALUES_NOT_KEPT), 1);
    // no project is current: every call answers "off"; the pass changes nothing and does not panic
    r.project.current.set(false);
    r.tell(BEFORE_FREEZE);
    r.tell(INSTALLED);
    assert_eq!(r.project.bytes_now(), before);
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
    assert_eq!(logged(&r.l.core, logk::FX_PART_IGNORED), 1);
    r.tell(BEFORE_FREEZE);
    assert_eq!(r.project.bytes_now(), foreign);
    r.l.unload(0);
}

/// The project service refuses the registration: it is logged once and asked again at each pass until it takes it (busy is not logged).
#[test]
fn a_refused_registration_is_logged_once_and_asked_again() {
    let _g = locked();
    let r = run(fixture_with_project());
    r.project.refuse_register.set(Some(E_NOT_FOUND));
    pass(&r.l);
    pass(&r.l);
    assert_eq!(logged(&r.l.core, logk::FX_PART_REFUSED), 1);
    r.project.refuse_register.set(None);
    pass(&r.l);
    assert_eq!(r.project.registered.get(), Some((3, 0)));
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
    assert_eq!(r.project.registered.get(), Some((3, 2327)));
    r.l.unload(0);
}
