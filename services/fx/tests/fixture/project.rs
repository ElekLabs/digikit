//! The project service and the project's kits as fx sees them: a fake of the part with a room, the image with a project of 129 kits, and one run of the service over them.
use super::probe::pass;
use super::*;
use core::cell::{Cell, RefCell};
use core::ptr::{addr_of_mut, write_volatile};
use core::sync::atomic::Ordering;
use dkrt_abi::mem::FwMem;
use dkrt_abi::profiles::DT2;
use dkrt_sdk::logk;
use dkrt_sdk::proto::{E_SET_FULL, E_SET_OFF};
use dkrt_svc_fx::image::{self, KitAnchors};
use dkrt_svc_fx::project_part::{part_event, ProjectLink, INSTALLED};
use dkrt_test_support::contract::{Fixture, Lifecycle};
use dkrt_test_support::{FakeCore, Provided, ServiceCall};

pub const PROJECT_CELL: u32 = 0x7100;
pub const PROJECT: u32 = 0x7200;
pub const DATA: u32 = 0x4010_0000;
pub const KIT_BASE: u32 = 0x100;
/// Odd, as the Digitone II's: a halfword of a kit is read and written a byte at a time.
pub const STRIDE: u32 = 0x2001;

/// The project service as fx sees it: one part, a room of `cap` bytes, and what fx asked.
pub struct FakeProject {
    pub part: RefCell<Vec<u8>>,
    pub current: Cell<bool>,
    pub cap: Cell<usize>,
    /// How often fx registered, and the reserve it last asked for.
    pub registers: Cell<u32>,
    pub reserve: Cell<u32>,
    pub refuse_register: Cell<Option<i32>>,
    /// Module code that is `init` runs: the project service takes a registration only there (`ModuleCallback::capture`), as on the device (E_CONTEXT otherwise).
    pub in_init: Cell<bool>,
}

impl FakeProject {
    pub fn new() -> &'static FakeProject {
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
    pub fn bytes_now(&self) -> Vec<u8> {
        self.part.borrow().clone()
    }
    pub fn set(&self, bytes: &[u8]) {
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
pub fn word_at(kit: u32, row: u32, w: u32) -> u32 {
    DATA + KIT_BASE + kit * STRIDE + 0x14 + 2 * (8 * row + w)
}

pub fn word(core: &FakeCore, kit: u32, row: u32, w: u32) -> i32 {
    unsafe { core.rd16(word_at(kit, row, w)) }
}

pub fn set_word(core: &FakeCore, kit: u32, row: u32, w: u32, v: i32) {
    unsafe { core.wr16(word_at(kit, row, w), v) }
}

pub fn kit_image(core: &mut FakeCore) {
    image_with_kit(core);
    unsafe {
        core.wr(PROJECT_CELL, PROJECT);
        core.wr(PROJECT + 0x10, DATA);
        // the live kit is kit 0
        core.wr(KIT_CELL, DATA + KIT_BASE);
    }
}

/// The hooks of a kit from a file written into kit `k` (the assignment to the live kit, the copy into an empty pattern): they mark the kit.
pub fn copied_to(k: usize) {
    image::DKRT_FXP_FILE_KITS[k / 8].fetch_or(1 << (k % 8), Ordering::Relaxed);
}

/// The hook of the stock loader: it notes that kit `k` was loaded in place.
pub fn loader_ran_on(k: usize) {
    // SAFETY: the test holds the lock of the suite
    unsafe {
        let at = addr_of_mut!(image::DKRT_FXP_KITS) as *mut u8;
        let b = at.add(k / 8);
        write_volatile(b, *b | 1 << (k % 8));
    }
}

pub fn logged(core: &FakeCore, reason: u32) -> usize {
    core.calls()
        .iter()
        .filter(|c| matches!(c, ServiceCall::Log { kind, args, .. } if *kind == logk::FX_PART && args[0] == reason))
        .count()
}

/// The `reason` words of the log kind `FX_PART`.
pub const FULL: u32 = 1;
pub const UNREADABLE: u32 = 3;
pub const REFUSED: u32 = 4;

pub struct Run {
    /// What the registration in `init` answered.
    pub status: i32,
    pub f: &'static Fixture,
    pub l: Lifecycle<'static, Provided<FxRecipe>>,
    pub project: &'static FakeProject,
}

pub fn run(f: &'static Fixture) -> Run {
    run_with(f, FakeProject::new())
}

pub fn run_with(f: &'static Fixture, project: &'static FakeProject) -> Run {
    reset_hooks();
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
    pub fn tell(&self, event: u32) {
        unsafe { part_event(core::ptr::null_mut(), event) };
        pass(&self.l);
    }
}

pub fn fixture_with_project() -> &'static Fixture {
    let mut f = fixture(DT2.id);
    f.image = kit_image;
    Box::leak(Box::new(f))
}

/// The counters and the kit set the hooks write, zero as at the start of the device.
pub fn reset_hooks() {
    // SAFETY: the test holds the lock of the suite
    unsafe {
        write_volatile(addr_of_mut!(image::DKRT_FXP_NSOUND), 0);
        write_volatile(addr_of_mut!(image::DKRT_FXP_NLOAD), 0);
        write_volatile(addr_of_mut!(image::DKRT_FXP_NINIT), 0);
        write_volatile(addr_of_mut!(image::DKRT_FXP_KITS), [0; 17]);
        for byte in &image::DKRT_FXP_FILE_KITS {
            byte.store(0, Ordering::Relaxed);
        }
    }
}
