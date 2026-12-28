//! The module list of a project and its restore (docs/design/digikit-project.md section 3, "Module list and restore"). The list is tag 1 of the `.dkp`: the content modules that were loaded at the stock save.
//!
//! - [`ModuleSet`](crate::current_project::ModuleSet): a list of module ids with their store hashes, at most `MODULES_MAX` (the runtime's module limit). It is read from the loaded modules (a save records it) and from an
//!   image (a load restores it).
//! - [`ModuleRestore`]: after a project's data is installed, the listed modules that are on the card and not loaded are loaded live, one after the other, through the runtime's live job
//!   (`Env::live_load`, the same job as DIGIKIT > MODULES). It only adds: a loaded module that the list does not name stays. A refusal of the transport playing waits for the stop; a
//!   module that is not on the card, that the store cannot search, or that the runtime refuses, is one warning and one log line, and the next one goes on. A busy store or live job
//!   asks the same entry again in the next pass; a busy card does so after `CARD_WAIT_MS`, up to `CARD_TRIES_MAX` times. The store is read only while no live job stages (`Env::live_op`):
//!   the live job shares the staging buffer. A load that ended well is added to the saved selection, as the menu saves the selection of a module it loads; a path or a selection that
//!   cannot take it is the warning `NotKept`, and the module stays loaded. UI task only.
//!
//! An entry that left the list since the pass started (the user removed the module) is not loaded; the pass keeps its place in the shorter list (`entry_left`).
//!
//! When a live job that the restore did not queue has ended and changed what is loaded or what there is room for (`job_ended`), the list is gone through once more, quietly: what
//! the project remembers comes back when there is room.
//!
//! No entry is started while a module change waits or runs (`Env::module_changes_pending`): a route move that waits for the stop goes before a load that wants its room.
//!
//! The restore starts its loads in a tick after the one that installed the data, so the runtime's reload of the modules whose settings changed can take the live job first; a module
//!
//! Layout: `ModuleRestore` (here, its carry in `carry.rs`). The types of the module list that the environment passes (`ModuleId`, `ModulePath`, `LoadedModule`, `LiveJob`,
//! `ModuleWarning`, `Event`) are in `env/`, and `ModuleSet` is with the current project.
//!
//! The restore of one project's module list.
use crate::current_project::CurrentProject;
use crate::env::{Env, Event, ModuleId, ModulePath, ModuleWarning, ID_MAX, MODULE_PATH_MAX};
use dkrt_sdk::logk;
use dkrt_sdk::proto::E_STATE;
use dkrt_sdk::{
    E_BUSY, E_CARD_BUSY, E_DSP_NOSPACE, E_LOADED, E_NOMEM, E_NOT_FOUND, E_PLAN_FIT, E_POOL,
    E_RELOAD_PLAYING, E_SEL_PATH, E_TOO_BIG, LIVE_LOAD, OK,
};

mod carry;

/// The restore asks again after this long when the transport played.
pub const PLAY_WAIT_MS: u32 = 1000;
/// The restore asks again after this long when the card is busy, at most `CARD_TRIES_MAX` times for one entry (the way the runtime's reload of changed settings counts).
pub const CARD_WAIT_MS: u32 = 1000;
pub const CARD_TRIES_MAX: u8 = 3;

/// Where the restore is with the entry at `ModuleRestore::at`.
#[repr(u8)] // an explicit tag, so that `Next` is all zero (the service is a bss static)
#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    /// No job is under way: the next tick looks for the entry's file.
    Next,
    /// The file of the entry is found (`ModuleRestore::file`): the next tick queues the live load.
    Queue,
    /// The live job of the entry is queued or running.
    Running,
    /// The transport played or the card was busy: the load of the entry is asked again from this time (ms, wraps).
    Waiting { until: u32 },
}

/// The restore of one project's module list. Owns the pending list, the entry it is at, the job in flight and the wait for the transport.
pub struct ModuleRestore {
    /// The entries of the project's module list (read in place from the bound image, so no cap), the entry `at` it is at and that entry's id (from the step `Queue` on and
    /// while the job runs, the id of the file in flight).
    total: u16,
    at: u16,
    entry: ModuleId,
    step: Step,
    /// The store path of the entry's file, from the step `Queue` on.
    file: ModulePath,
    /// The busy-card refusals of the entry.
    card_tries: u8,
    /// The project change the list came from (`CurrentProject::epoch`), and the slot of the project, for the log.
    epoch: u32,
    slot: u32,
    /// The serial of the live job of the last load the restore queued.
    own: u32,
    /// Room may have changed since the pass started: the list is gone through once more.
    again: bool,
    /// This pass tries again what an earlier one could not load: a refusal and a missing file are told in the log only.
    quiet: bool,
}

impl ModuleRestore {
    pub const fn new() -> ModuleRestore {
        ModuleRestore {
            total: 0,
            at: 0,
            entry: ModuleId::EMPTY,
            step: Step::Next,
            file: ModulePath::EMPTY,
            card_tries: 0,
            epoch: 0,
            slot: 0,
            own: 0,
            again: false,
            quiet: false,
        }
    }

    /// Is a module of the list still to be looked at, or its job running? For a host test that drives the service by hand.
    pub fn busy(&self) -> bool {
        self.at < self.total || self.again
    }

    /// The entry at place `at` left the list: the entries after it are one place down.
    pub fn entry_left(&mut self, at: usize) {
        if at < self.at as usize {
            self.at -= 1;
        }
        if at < self.total as usize {
            self.total -= 1;
        }
    }

    /// The live job `serial` ended and changed what is loaded or what there is room for. A job of another than the restore starts one more pass over the list, after the one
    /// that runs; the restore's own loads do not, so two entries that never fit are tried once.
    pub fn job_ended(&mut self, serial: u32) {
        if serial != self.own {
            self.again = true;
        }
    }

    /// One UI pass. A new project (the bound project's data was installed since the last pass) replaces the pending list with its own and starts nothing in this pass.
    pub fn step<E: Env + ?Sized>(&mut self, env: &mut E, bound: &CurrentProject) {
        if bound.epoch() != self.epoch {
            self.replace(bound);
            return;
        }
        if self.at >= self.total {
            if self.again {
                self.start_pass(bound);
                self.quiet = true;
            }
            return;
        }
        if let Step::Waiting { until } = self.step {
            if (env.now_ms().wrapping_sub(until) as i32) < 0 {
                return;
            }
            self.step = Step::Queue;
        }
        // the changes of the loaded modules go first: a move leaves the room that an entry may want
        if self.step != Step::Running && env.module_changes_pending() {
            return;
        }
        if self.step == Step::Next && !self.read_entry(bound) {
            return;
        }
        // asked until the load is queued: the user may remove the module while the entry waits
        if self.step != Step::Running && !bound.lists(&self.entry) {
            // the entry after it moved to this place
            self.card_tries = 0;
            self.step = Step::Next;
            return;
        }
        match self.step {
            Step::Running => {
                let at = self.at;
                let listed = bound.lists(&self.entry);
                self.poll_job(env);
                // the entry left while its job ran: the next one is in its place already
                if !listed {
                    self.at = at;
                }
            }
            Step::Queue => self.queue_entry(env),
            _ => self.begin_entry(env),
        }
    }

    /// The pending list becomes the module list of the project that is bound now: none for no project or a stock project. A job of the old list that runs goes on in the runtime;
    /// the next load waits for it (`E_BUSY`).
    fn replace(&mut self, bound: &CurrentProject) {
        self.epoch = bound.epoch();
        self.slot = bound.slot().as_i32() as u32;
        self.quiet = false;
        self.start_pass(bound);
    }

    fn start_pass(&mut self, bound: &CurrentProject) {
        self.again = false;
        self.total = crate::dkp::modules(bound.image_bytes())
            .count()
            .min(u16::MAX as usize) as u16;
        self.at = 0;
        self.step = Step::Next;
    }

    fn entry(&self) -> ModuleId {
        self.entry
    }

    /// Take the id of entry `at` from the bound image. An id no module can have is skipped (one that is too long is not a module): `false`, and the next pass looks at the next entry.
    fn read_entry(&mut self, bound: &CurrentProject) -> bool {
        let id = crate::dkp::modules(bound.image_bytes())
            .nth(self.at as usize)
            .and_then(|(id, _)| ModuleId::new(id));
        match id {
            Some(id) => {
                self.entry = id;
                true
            }
            None => {
                self.advance();
                false
            }
        }
    }

    /// The entry is done (loaded, skipped or refused): the next one.
    fn advance(&mut self) {
        self.at += 1;
        self.card_tries = 0;
        self.step = Step::Next;
    }

    /// One `PROJECT_MODULE` event for the entry.
    fn log<E: Env + ?Sized>(&self, env: &mut E, what: u32, status: i32) {
        env.log(
            logk::PROJECT_MODULE,
            [
                self.slot,
                what,
                status as u32,
                self.at as u32,
                self.entry().hash(),
            ],
        );
    }

    /// The warning of a refusal or a missing file; a pass that tries again stays silent.
    fn warn_failed<E: Env + ?Sized>(&self, env: &mut E, warning: ModuleWarning, id: &ModuleId) {
        if !self.quiet {
            env.warn_module(warning, id);
        }
    }

    /// Look at the entry: skip a module that is loaded, find the file of one that is not (the one search of the entry) and go on to queue its live load; warn for one that is not on the
    /// card or cannot be searched for. The search reads the store, so it waits while a live job stages.
    fn begin_entry<E: Env + ?Sized>(&mut self, env: &mut E) {
        let id = self.entry();
        if env.find_loaded(&id).is_some() {
            self.advance();
            return;
        }
        if env.live_op() != 0 {
            return;
        }
        match env.find_module_file(id.file().as_bytes()) {
            Ok(path) => {
                self.file = path;
                self.step = Step::Queue;
            }
            // the store is held by another: the same entry in the next pass
            Err(E_BUSY) => {}
            Err(E_NOT_FOUND) => {
                self.log(env, Event::MISSING, 0);
                self.warn_failed(env, ModuleWarning::Missing, &id);
                self.advance();
            }
            // the store could not be searched: the module is not known to be missing
            Err(status) => {
                self.log(env, Event::REFUSED, status);
                self.warn_failed(env, ModuleWarning::Refused, &id);
                self.advance();
            }
        }
    }

    /// Queue the live load of the entry's file. A path the saved selection cannot take is told when the load is queued; the load goes on.
    fn queue_entry<E: Env + ?Sized>(&mut self, env: &mut E) {
        let id = self.entry();
        let file = self.file;
        let queued = env.live_load(&file);
        if queued == OK {
            self.own = env.live_job().serial;
            self.step = Step::Running;
            self.log(env, Event::QUEUED, 0);
            if !file.fits_selection() {
                self.not_kept(env, E_SEL_PATH, &id);
            }
        } else {
            self.not_started(env, queued, &id);
        }
    }

    /// The module is loaded and will not be loaded at the next boot: one log line and one warning.
    fn not_kept<E: Env + ?Sized>(&self, env: &mut E, status: i32, id: &ModuleId) {
        self.log(env, Event::NOT_KEPT, status);
        env.warn_module(ModuleWarning::NotKept, id);
    }

    /// The runtime did not queue the job, or the job ended with a refusal, with `status`.
    fn not_started<E: Env + ?Sized>(&mut self, env: &mut E, status: i32, id: &ModuleId) {
        if status == E_BUSY || status == E_STATE {
            // another live job or a store write: the same load again in the next pass
            self.step = Step::Queue;
        } else if status == E_CARD_BUSY && self.card_tries < CARD_TRIES_MAX {
            self.card_tries += 1;
            self.step = Step::Waiting {
                until: env.now_ms().wrapping_add(CARD_WAIT_MS),
            };
        } else if status == E_RELOAD_PLAYING {
            // load on stop: asked again every `PLAY_WAIT_MS` until the transport stops, and counted for no try
            self.step = Step::Waiting {
                until: env.now_ms().wrapping_add(PLAY_WAIT_MS),
            };
        } else if status == E_LOADED {
            self.advance();
        } else {
            self.log(env, Event::REFUSED, status);
            let fit = [E_NOMEM, E_TOO_BIG, E_POOL, E_PLAN_FIT, E_DSP_NOSPACE].contains(&status);
            let warning = if fit {
                ModuleWarning::NoFit
            } else {
                ModuleWarning::Refused
            };
            self.warn_failed(env, warning, id);
            self.advance();
        }
    }

    /// The job of the entry runs: when it ended, take its result. The job state is the runtime's, shared with the menu and the reload of changed settings; a job that is not a load
    /// is another one's, and the entry is looked at again.
    fn poll_job<E: Env + ?Sized>(&mut self, env: &mut E) {
        let job = env.live_job();
        if job.phase == 1 {
            return;
        }
        let id = self.entry();
        if env.find_loaded(&id).is_some() {
            // a path that cannot be kept was told when the load was queued
            let selection = if self.file.fits_selection() {
                env.selection_add(&self.file)
            } else {
                OK
            };
            self.log(env, Event::DONE, selection);
            if selection != OK {
                self.not_kept(env, selection, &id);
            }
            self.advance();
        } else if job.op == LIVE_LOAD && job.phase == 2 && job.result != OK {
            self.not_started(env, job.result, &id);
        } else {
            self.step = Step::Queue;
        }
    }
}

impl Default for ModuleRestore {
    fn default() -> Self {
        Self::new()
    }
}
