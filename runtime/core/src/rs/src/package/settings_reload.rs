//! The reload of modules whose settings changed behind their back. A service that changes what a module's settings return (the settings overlay, `settings_overlay.rs`)
//! names the module with `dkc_settings_changed(owner)`; the module re-reads its settings in `init`, so the runtime reloads it (the live job of `reload/`).
//!
//! `ReloadQueue` keeps one `ModuleReload` per module record and runs one reload at a time, once per UI pass (`poll`). A module named by `dkc_settings_changed` is reloaded only when it
//! opened its settings (`dk_settings_open` in `init`): one that did not, or that is not loaded, reads nothing it could re-read. A module named by `dkc_reload_when_possible` is reloaded
//! when it is loaded, whatever it opened: the caller knows what the module's registration reads. All calls run in the UI task.
//!
//! The rules of a reload that does not go through. A module that waits holds no other back: the next pass takes the first one that does not wait.
//!
//! - a SETTINGS page of the module is open: no job is queued, and the reload is queued when the page is left.
//! - the transport plays (`E_RELOAD_PLAYING`), or a page opened while the job ran (`E_RELOAD_MENUS`): load on stop, or on leaving the page. The reload waits and is tried
//!   again; it counts for no try.
//! - another refusal or a failure (an open upload, safe mode: nothing a retry changes soon): three tries, with a wait between, then the module is dropped.
//! - a change that arrives while the module's job runs is not lost: each change bumps the module's generation and a job that ends well clears the wait only when
//!   the generation is the one it started with.
use core::ptr::addr_of_mut;
use dkrt_sdk::proto::E_STATE;
use dkrt_sdk::{E_BUSY, E_RELOAD_MENUS, E_RELOAD_PLAYING, LIVE_RELOAD, OK};

/// A reload that is refused or fails this many times is dropped; the wait between tries is in UI passes.
const TRIES_MAX: u8 = 3;
const RETRY_PASSES: u16 = 120;

/// What the queue keeps for one module record.
#[derive(Clone, Copy)]
pub struct ModuleReload {
    /// The module opened its settings in `init` (cleared when the record is unloaded).
    opened: bool,
    /// The settings changed and the module waits for its reload.
    pending: bool,
    /// Counts the changes: a job clears `pending` only when no change came since it started.
    generation: u16,
    /// The tries that failed since the last change.
    tries: u8,
    /// UI passes to wait before the next try.
    wait: u16,
}

impl ModuleReload {
    const NONE: ModuleReload = ModuleReload {
        opened: false,
        pending: false,
        generation: 0,
        tries: 0,
        wait: 0,
    };
}

/// The live job's state, as far as the queue reads it.
pub struct JobState {
    /// 1 queued or running.
    pub phase: u32,
    pub result: i32,
}

/// What the queue needs from the system: the live job and the module records.
pub trait System {
    fn job(&mut self) -> JobState;
    /// Queue a reload of the module in record `rec`: the status of `dkrt_live`.
    unsafe fn queue_reload(&mut self, rec: usize) -> i32;
    /// The record of the loaded module with id `id`.
    fn rec_of(&self, id: &[u8]) -> Option<usize>;
    /// Does record `rec` carry the module id `id` (loaded or not: the name stays while the module is torn down)?
    fn named(&self, rec: usize, id: &[u8]) -> bool;
    /// Is a module loaded in record `rec`?
    fn loaded(&self, rec: usize) -> bool;
    /// Is a SETTINGS page of the module in record `rec` open (`dkrt_menu_built`)? A reload is refused while it is.
    fn held(&self, rec: usize) -> bool;
}

pub struct ReloadQueue {
    mods: [ModuleReload; dkrt_abi::REC_CEIL],
    /// The record whose reload job is queued or running, and the generation the job started with.
    queued: Option<(usize, u16)>,
}

impl ReloadQueue {
    pub const fn new() -> ReloadQueue {
        ReloadQueue {
            mods: [ModuleReload::NONE; dkrt_abi::REC_CEIL],
            queued: None,
        }
    }

    /// The module of record `rec` opened its settings.
    pub fn note_opened(&mut self, rec: usize) {
        if rec < dkrt_abi::REC_CEIL {
            self.mods[rec].opened = true;
        }
    }

    /// The module of record `rec` is unloaded (or replaced by another file): the next module in the record has opened nothing, and a wait for the old one is not the new one's.
    /// The reload job itself unloads its record: its own wait stays.
    pub fn note_unloaded(&mut self, rec: usize) {
        if rec >= dkrt_abi::REC_CEIL {
            return;
        }
        let m = &mut self.mods[rec];
        m.opened = false;
        if self.queued.map(|q| q.0) != Some(rec) {
            m.pending = false;
            m.tries = 0;
            m.wait = 0;
        }
    }

    /// Does a module wait for its reload, or run it?
    pub fn pending(&self) -> bool {
        self.mods.iter().any(|m| m.pending)
    }

    /// The provider of the changes is gone: nothing waits, nothing is queued.
    pub fn forget_all(&mut self) {
        for m in self.mods.iter_mut() {
            m.pending = false;
            m.tries = 0;
            m.wait = 0;
        }
        self.queued = None;
    }

    /// `dkc_settings_changed`: the settings of module `id` changed. The module waits for a reload when it opened its settings. While its own reload job runs the module has no
    /// open settings between the teardown and the new `init`: the change counts then too.
    pub fn changed<S: System>(&mut self, sys: &S, id: &[u8]) {
        let rec = match sys.rec_of(id) {
            Some(r) if self.mods[r].opened => r,
            Some(_) => return,
            None => match self.queued {
                Some((q, _)) if sys.named(q, id) => q,
                _ => return,
            },
        };
        let m = &mut self.mods[rec];
        m.pending = true;
        m.tries = 0;
        m.generation = m.generation.wrapping_add(1);
    }

    /// `dkc_reload_when_possible`: the loaded module `id` is to be reloaded, whether it opened its settings or not (a service changed something the module's registration reads).
    /// It waits like a module whose settings changed: the same retries, load on stop, one job at a time.
    pub fn reload_when_possible<S: System>(&mut self, sys: &S, id: &[u8]) {
        let Some(rec) = sys.rec_of(id) else { return };
        if self.queued.map(|q| q.0) == Some(rec) {
            // its own reload is queued or running and carries what the caller saved before this call
            return;
        }
        let m = &mut self.mods[rec];
        m.pending = true;
        m.tries = 0;
        m.generation = m.generation.wrapping_add(1);
    }

    /// Once per UI pass: the end of the running job, else the next reload. One live job at a time.
    pub unsafe fn poll<S: System>(&mut self, sys: &mut S) {
        if !self.pending() {
            return;
        }
        for m in self.mods.iter_mut() {
            m.wait = m.wait.saturating_sub(1);
        }
        let job = sys.job();
        if let Some((rec, started)) = self.queued {
            if job.phase == 1 {
                return;
            }
            self.queued = None;
            self.ended(rec, started, job.result);
            return;
        }
        if job.phase == 1 {
            return;
        }
        // a module whose page is open gets no job (it would be refused): it is asked again each pass, and holds no other back
        let Some(rec) = (0..self.mods.len())
            .find(|&rec| self.mods[rec].pending && self.mods[rec].wait == 0 && !sys.held(rec))
        else {
            return;
        };
        if !sys.loaded(rec) {
            self.mods[rec].pending = false;
            return;
        }
        let started = self.mods[rec].generation;
        let r = sys.queue_reload(rec);
        if r == OK {
            self.queued = Some((rec, started));
        } else if r == E_BUSY || r == E_STATE {
            // another live job or a store write: the next pass
        } else {
            self.ended(rec, started, r);
        }
    }

    /// The reload of `rec` that started at generation `started` ended with `result` (a job's, or the refusal of its queueing).
    fn ended(&mut self, rec: usize, started: u16, result: i32) {
        let m = &mut self.mods[rec];
        if result == OK {
            if m.generation == started {
                m.pending = false;
            } else {
                // a change came meanwhile: the new values are not the ones the job loaded
                m.tries = 0;
            }
        } else if result == E_RELOAD_PLAYING || result == E_RELOAD_MENUS {
            // wait and try again, however long the transport plays or the page stays open
            m.wait = RETRY_PASSES;
        } else {
            m.tries += 1;
            if m.tries >= TRIES_MAX {
                m.pending = false;
            }
            m.wait = RETRY_PASSES;
        }
    }
}

static mut QUEUE: ReloadQueue = ReloadQueue::new();

fn queue() -> &'static mut ReloadQueue {
    unsafe { &mut *addr_of_mut!(QUEUE) }
}

/// The system as the runtime is: the live job (`reload/`) and the module records.
struct Real;

impl System for Real {
    fn job(&mut self) -> JobState {
        let s = crate::package::reload::state();
        JobState {
            phase: s.phase as u32,
            result: s.result,
        }
    }
    unsafe fn queue_reload(&mut self, rec: usize) -> i32 {
        crate::package::reload::dkrt_live(LIVE_RELOAD, crate::package::records::path(rec).as_ptr())
    }
    fn rec_of(&self, id: &[u8]) -> Option<usize> {
        (0..dkrt_abi::REC_CEIL).find(
            |&rec| unsafe { crate::package::records::module(rec).used != 0 } && self.named(rec, id),
        )
    }
    fn named(&self, rec: usize, id: &[u8]) -> bool {
        unsafe {
            let m = crate::package::records::module(rec);
            core::slice::from_raw_parts(
                m.name.as_ptr(),
                dkrt_abi::mem::cstr_len(m.name.as_ptr(), 31),
            ) == id
        }
    }
    fn loaded(&self, rec: usize) -> bool {
        unsafe { crate::package::records::module(rec).used != 0 }
    }
    fn held(&self, rec: usize) -> bool {
        unsafe { crate::package::records::menus_held(rec) }
    }
}

/// `dkc_settings_changed`.
pub unsafe fn changed(id: &[u8]) {
    queue().changed(&Real, id)
}

/// `dkc_reload_when_possible`.
pub unsafe fn reload_when_possible(id: &[u8]) {
    queue().reload_when_possible(&Real, id)
}

/// The module of record `rec` opened its settings (`dk_settings_open` in `init`).
pub unsafe fn note_opened(rec: usize) {
    queue().note_opened(rec)
}

/// The module of record `rec` is unloaded (`Loader::release_record`).
pub unsafe fn note_unloaded(rec: usize) {
    queue().note_unloaded(rec)
}

/// The provider of the changes is gone.
pub unsafe fn forget_all() {
    queue().forget_all()
}

/// Is any module change waiting or running: a reload of this queue, a live job (with its end of change), or a take-down that the manager drives by itself
/// (`Rt::taking_down`: not one that only a held package is left of)? The one place that answers it.
pub unsafe fn module_changes_pending() -> bool {
    queue().pending()
        || crate::package::reload::change_pending()
        || crate::package::lifecycle::get().is_some_and(|rt| rt.taking_down())
}

/// Once per UI pass.
pub unsafe fn poll() {
    queue().poll(&mut Real)
}

#[cfg(test)]
mod tests;
