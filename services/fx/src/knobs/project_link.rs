//! What fx asks of the project service and of the kit layout, as one trait the owner holds, and the project's window onto fx's part.
//!
//! `ProjectLink` is the seam between the two services: on the ColdFire it is `Real` (the `dk_project_part_*` exports of the project service, a hard need of this file), on a host
//! build it is `Absent` or a fake of a test. The events of the project service (`installed`, `before_freeze`) come back through `part_event`, which only notes them; the next pass of the
//! owner works them off (it runs in the same task, so the note needs no lock).
use super::part_window::{Full, PartWindow};
use crate::image::KitAnchors;
use core::ptr::{addr_of_mut, read_volatile, write_volatile};

/// The tag of fx's part in the project's `.dkp`.
pub(crate) const TAG: u32 = 3;
/// `PartCall` events of the project service (`services/project/src/record_part.rs`).
pub const INSTALLED: u32 = 0;
pub const BEFORE_FREEZE: u32 = 1;

/// The calls into the project service (`dk_project_part_*`) and the layout of the kits, which is a port fact. A call that is refused gives the status code of the service.
pub trait ProjectLink {
    /// Register the part `tag` with the project service. Registering makes an `installed` event due when a project is current, so it is done once. 0, or `E_BUSY` (call again) or another
    /// refusal.
    fn register(&self, tag: u32) -> i32;
    /// Keep `bytes` of the image free for the part `tag` (0: none). It changes the reserve only: no event becomes due. Safe to repeat.
    fn reserve(&self, tag: u32, bytes: u32) -> i32;
    /// The bytes of the part now (an empty slice: the project holds none); an error when no project is current or the part is not registered.
    fn bytes(&self, tag: u32) -> Result<&[u8], i32>;
    /// Replace `remove` bytes at `at` by `insert` bytes: where the `insert` bytes are (null for 0), or the refusal. The bytes are valid until the next call.
    fn splice(&self, tag: u32, at: usize, remove: usize, insert: usize) -> Result<*mut u8, i32>;
    /// Where the kit objects are in the project.
    fn kit_anchors(&self) -> KitAnchors;
}

/// No project service (a host build): the registration is taken and every other call answers "not found". The owner of a host build starts with it.
pub struct Absent;

impl ProjectLink for Absent {
    fn register(&self, _: u32) -> i32 {
        0
    }
    fn reserve(&self, _: u32, _: u32) -> i32 {
        dkrt_sdk::E_NOT_FOUND
    }
    fn bytes(&self, _: u32) -> Result<&[u8], i32> {
        Err(dkrt_sdk::E_NOT_FOUND)
    }
    fn splice(&self, _: u32, _: usize, _: usize, _: usize) -> Result<*mut u8, i32> {
        Err(dkrt_sdk::E_NOT_FOUND)
    }
    fn kit_anchors(&self) -> KitAnchors {
        KitAnchors::default()
    }
}

/// The project service of the card: its exports, which `project.dks` provides and this file hard-needs (`fx` is loaded after it and reloaded with it).
#[cfg(target_arch = "m68k")]
pub struct Real;

#[cfg(target_arch = "m68k")]
impl ProjectLink for Real {
    fn register(&self, tag: u32) -> i32 {
        extern "C" {
            fn dk_project_part_register(
                tag: u32,
                f: Option<unsafe extern "C" fn(*mut u8, u32)>,
                arg: *mut u8,
            ) -> i32;
        }
        // SAFETY: `part_event` is this file's own function
        unsafe { dk_project_part_register(tag, Some(part_event), core::ptr::null_mut()) }
    }
    fn reserve(&self, tag: u32, bytes: u32) -> i32 {
        extern "C" {
            fn dk_project_part_reserve(tag: u32, bytes: u32) -> i32;
        }
        // SAFETY: a plain call into the project service
        unsafe { dk_project_part_reserve(tag, bytes) }
    }
    fn bytes(&self, tag: u32) -> Result<&[u8], i32> {
        extern "C" {
            fn dk_project_part_bytes(tag: u32, out: *mut *const u8) -> i32;
        }
        let mut at: *const u8 = core::ptr::null();
        // SAFETY: the pointer slot is ours; the bytes are valid until the next call into the project service, which the borrow of `self` and the `&mut` of the window do not outlive
        unsafe {
            let n = dk_project_part_bytes(tag, &mut at);
            if n < 0 {
                Err(n)
            } else if n == 0 {
                Ok(&[])
            } else {
                Ok(core::slice::from_raw_parts(at, n as usize))
            }
        }
    }
    fn splice(&self, tag: u32, at: usize, remove: usize, insert: usize) -> Result<*mut u8, i32> {
        extern "C" {
            fn dk_project_part_splice(
                tag: u32,
                at: u32,
                remove: u32,
                insert: u32,
                out: *mut *mut u8,
            ) -> i32;
        }
        let mut out: *mut u8 = core::ptr::null_mut();
        // SAFETY: the pointer slot is ours
        let r = unsafe {
            dk_project_part_splice(tag, at as u32, remove as u32, insert as u32, &mut out)
        };
        if r == 0 {
            Ok(out)
        } else {
            Err(r)
        }
    }
    fn kit_anchors(&self) -> KitAnchors {
        KitAnchors::of_port()
    }
}

/// The part's window over the project service: fx reads and replaces its bytes through it and keeps nothing between two calls. Every refusal of the service (no room, no project, busy) is
/// `Full` here: nothing changed.
pub(crate) struct ProjectWindow<'a>(pub(crate) &'a dyn ProjectLink);

impl PartWindow for ProjectWindow<'_> {
    fn bytes(&self) -> &[u8] {
        self.0.bytes(TAG).unwrap_or(&[])
    }

    fn replace(&mut self, at: usize, remove: usize, insert: usize) -> Result<&mut [u8], Full> {
        let out = self.0.splice(TAG, at, remove, insert).map_err(|_| Full)?;
        if insert == 0 || out.is_null() {
            return Ok(&mut []);
        }
        // SAFETY: the project service gave `insert` writable bytes at `out`: the part's bytes `at .. at + insert`
        Ok(unsafe { core::slice::from_raw_parts_mut(out, insert) })
    }
}

/// What the project service told since the last pass: bits of `INSTALLED` and `BEFORE_FREEZE` events. Written by `part_event` and taken by the owner, both in the UI task.
static mut EVENTS: u32 = 0;

/// The callback of the registered part (`project_part_fn`): note the event. The work is done by the next pass of the owner, which has the core and the link.
///
/// # Safety
/// Called by the project service in the UI task as this service.
pub unsafe extern "C" fn part_event(_arg: *mut u8, event: u32) {
    let at = addr_of_mut!(EVENTS);
    write_volatile(at, read_volatile(at) | 1 << (event & 31));
}

/// The events noted since the last call, as bits (`1 << INSTALLED`, `1 << BEFORE_FREEZE`).
pub(crate) fn take_events() -> u32 {
    // SAFETY: the one other writer, `part_event`, runs in the same task
    unsafe {
        let at = addr_of_mut!(EVENTS);
        let e = read_volatile(at);
        write_volatile(at, 0);
        e
    }
}
