//! fx and the project service joined: `ProjectLink` over the real `ProjectService` (as `services/project/dks/src/glue/part.rs` calls it), the fake store of the project tests, the fake kits of
//! the fx tests, one UI pass in the device's order and the firmware's side of a load and of a save.
use crate::fixture::probe::pass;
use crate::fixture::*;
use crate::rig::Rig;
use core::cell::{Cell, RefCell};
use core::ptr::{addr_of_mut, write_volatile};
use dkrt_abi::core_api::ModuleFn;
use dkrt_abi::mem::FwMem;
use dkrt_abi::module_callback::ModuleCallback;
use dkrt_svc_fx::image::{self, KitAnchors};
use dkrt_svc_fx::knobs::{part_event, ProjectLink};
use dkrt_test_support::contract::{Fixture, Lifecycle};
use dkrt_test_support::{FakeCore, Provided};

pub const PROJECT_CELL: u32 = 0x7100;
pub const PROJECT: u32 = 0x7200;
pub const DATA: u32 = 0x4010_0000;
pub const KIT_BASE: u32 = 0x100;
/// Odd, as the Digitone II's.
pub const STRIDE: u32 = 0x101;
/// The record of the core that stands for the fx service file: the owner of the part's callback.
const FX_FILE: u8 = 30;
/// The kits of a project, and the scratch kit.
pub const KITS: usize = 129;

/// `ProjectLink` over the real owner, call for call as the file's exports do it (`glue/part.rs`): the same status words, the same pointers, the callback through `PartCall`.
pub struct Seam {
    pub rig: RefCell<Rig>,
    callback: Cell<Option<ModuleCallback>>,
}

impl Seam {
    pub fn new(rig: Rig) -> &'static Seam {
        Box::leak(Box::new(Seam {
            rig: RefCell::new(rig),
            callback: Cell::new(None),
        }))
    }

    /// MODULES phase: the project file's tick fires the calls that are due, outside the owner's borrow, as the file does (`glue::part::tick`).
    fn fire(&self, core: &FakeCore) {
        loop {
            let call = self.rig.borrow_mut().p.take_part_call();
            let Some(call) = call else { return };
            let status = call.fire(core);
            self.rig.borrow_mut().p.part_fired(&call, status);
        }
    }
}

impl ProjectLink for Seam {
    fn register(&self, tag: u32) -> i32 {
        let callback = self.callback.get().expect("the owner exists");
        self.rig
            .borrow_mut()
            .p
            .part_register(u8::try_from(tag).unwrap(), callback)
    }
    fn reserve(&self, tag: u32, bytes: u32) -> i32 {
        self.rig
            .borrow_mut()
            .p
            .part_reserve(u8::try_from(tag).unwrap(), bytes)
    }
    fn bytes(&self, tag: u32) -> Result<&[u8], i32> {
        let rig = self.rig.borrow();
        match rig.p.part_bytes(u8::try_from(tag).unwrap()) {
            // SAFETY: as the glue's pointer: valid until the next call into the service
            Ok(b) if b.is_empty() => Ok(&[]),
            Ok(b) => Ok(unsafe { core::slice::from_raw_parts(b.as_ptr(), b.len()) }),
            Err(status) => Err(status),
        }
    }
    fn splice(&self, tag: u32, at: usize, remove: usize, insert: usize) -> Result<*mut u8, i32> {
        let mut rig = self.rig.borrow_mut();
        rig.p
            .part_splice(u8::try_from(tag).unwrap(), at, remove, insert)
            .map(|w| w.as_mut_ptr())
    }
    fn kit_anchors(&self) -> KitAnchors {
        KitAnchors {
            base: KIT_BASE,
            stride: STRIDE,
            project_ptr: PROJECT_CELL,
        }
    }
}

pub fn word_at(kit: usize, row: usize, w: usize) -> u32 {
    DATA + KIT_BASE + kit as u32 * STRIDE + 0x14 + 2 * (8 * row + w) as u32
}

pub fn kit_image(core: &mut FakeCore) {
    image_with_kit(core);
    unsafe {
        core.wr(PROJECT_CELL, PROJECT);
        core.wr(PROJECT + 0x10, DATA);
        core.wr(KIT_CELL, DATA + KIT_BASE);
    }
}

/// The device: the fx owner, the real project owner, and the firmware's kits.
pub struct World {
    pub f: &'static Fixture,
    pub l: Lifecycle<'static, Provided<FxRecipe>>,
    pub seam: &'static Seam,
    /// The words of each placed row as the effect gave them (what the init hook writes into a kit).
    defaults: RefCell<Vec<(usize, Vec<i32>)>>,
}

impl World {
    /// The fx file's `init` over the real project owner: the part is registered here.
    pub fn start(rig: Rig) -> World {
        // SAFETY: the test holds the lock of the suite; the firmware's set of loaded kits starts empty
        unsafe { core::ptr::write_bytes(addr_of_mut!(image::DKRT_FXP_KITS) as *mut u8, 0, 17) };
        let mut f = fixture(dkrt_abi::profiles::DT2.id);
        f.image = kit_image;
        let f: &'static Fixture = Box::leak(Box::new(f));
        let l = Lifecycle::<Provided<FxRecipe>>::new(f);
        // the records below the file's keep the fake core's name for a module, as with no table
        (1..FX_FILE).for_each(|o| l.core.load_module(o, b"fake"));
        l.core.load_module(FX_FILE, b"core/services/fx");
        let seam = Seam::new(rig);
        let cb = unsafe {
            ModuleCallback::of(
                &l.core,
                FX_FILE,
                part_event as ModuleFn,
                core::ptr::null_mut(),
            )
        };
        seam.callback.set(cb);
        let status = l.driver.with_instance(|fx| fx.use_project(&l.core, seam));
        assert_eq!(status, 0, "the project service takes the registration");
        World {
            f,
            l,
            seam,
            defaults: RefCell::new(vec![]),
        }
    }

    /// One UI pass in the order of `TICK_STEPS` (`runtime/core/src/rs/src/tick.rs`): LATE (the fx pass, which works off the events), LAST (the project pass), then MODULES (the file's
    /// tick, which fires the part's calls: the part only notes them, the next pass works them off).
    pub fn ui_pass(&self) {
        pass(&self.l);
        self.seam.rig.borrow_mut().pass();
        self.seam.fire(&self.l.core);
    }

    /// Passes until the project service is idle and fx has worked off what it noted.
    pub fn settle(&self) {
        for _ in 0..400 {
            self.ui_pass();
            let r = self.seam.rig.borrow();
            if !r.p.busy() && !r.fr().posted {
                drop(r);
                for _ in 0..3 {
                    self.ui_pass();
                }
                return;
            }
        }
        panic!("the service did not settle");
    }

    /// The effect of module `m` arrives in row `row` (the module's load).
    pub fn effect(&self, row: usize, m: &dkrt_test_support::contract::Module) {
        assert_eq!(self.l.load(row, m), dkrt_sdk::OK);
        self.ui_pass();
        let words = (0..8).map(|w| self.word(0, row, w)).collect();
        self.defaults.borrow_mut().push((row, words));
    }

    pub fn word(&self, kit: usize, row: usize, w: usize) -> i32 {
        unsafe { self.l.core.rd16(word_at(kit, row, w)) }
    }

    pub fn set(&self, kit: usize, row: usize, w: usize, v: i32) {
        unsafe { self.l.core.wr16(word_at(kit, row, w), v) }
    }

    /// The firmware makes kit `k`: the init hook writes the effects' defaults into it, and the loader hook notes it (`DKRT_FXP_KITS`).
    pub fn firmware_kit(&self, k: usize) {
        for (row, words) in self.defaults.borrow().iter() {
            for (w, v) in words.iter().enumerate() {
                self.set(k, *row, w, *v);
            }
        }
        // SAFETY: the test holds the lock of the suite
        unsafe {
            let at = addr_of_mut!(image::DKRT_FXP_KITS) as *mut u8;
            let b = at.add(k / 8);
            write_volatile(b, *b | 1 << (k % 8));
        }
    }

    /// The firmware decodes a project: every kit, the scratch kit last.
    pub fn firmware_decode(&self) {
        (0..KITS).for_each(|k| self.firmware_kit(k));
    }

    /// The firmware makes `first..last` of the kits (a decode that a UI pass interrupts).
    pub fn firmware_kits(&self, first: usize, last: usize) {
        (first..last).for_each(|k| self.firmware_kit(k));
    }

    /// The card and the firmware list go on, the owners are new: a restart. The kits, the core and the fx owner are new (their image is the fixture's).
    pub fn restart(self, live_bring_up: bool) -> World {
        self.l.unload(0);
        let rig = std::mem::replace(&mut *self.seam.rig.borrow_mut(), Rig::new());
        drop(self);
        let mut rig = rig;
        // a live bring-up (the runtime's live job runs) binds from the firmware's current slot; at a boot the stock setter names the project
        rig.f().firmware_slot = live_bring_up.then_some(12);
        rig.f().job.phase = u32::from(live_bring_up);
        rig.restart();
        rig.f().job.phase = 0;
        World::start(rig)
    }

    pub fn unload(&self, row: usize) {
        self.l.unload(row);
    }
}
