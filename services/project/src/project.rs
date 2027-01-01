//! `ProjectService<H>`: the owner of the service (docs/design/digikit-project.md sections 2 to 6, docs/design/project-structure.md). It holds the parts and the host, runs one UI pass,
//! and is the `Provider` of the service file (the file's cell `DK_SVC_OWNER` holds the one instance; `start` makes it in `init`, `stop` ends it in `fini`).
//!
//! The six hooks of the stock project paths (`hooks.s` of the service file) only record into [`HookRecord`]; [`ProjectService::pass`] takes what they recorded and does the work.
//! Each part owns its state and does its own work:
//!
//! - [`CurrentProject`] (`current_project/`): the current project, its live image, its file; it binds, unbinds, freezes and marks itself written.
//! - [`ProjectWork`] (`project_work/`): what is to be done on the card: the queue, the listing, the plan, the tasks, the busy clock. It says what happened ([`Outcome`]).
//! - [`ModuleRestore`] (`module_restore/`): after a project's data is installed, the live load of the modules of its module list that are on the card and not loaded.
//! - [`ProjectBrowser`] (`project_browser/`): the list of projects and the summary of one project for the Project Manager.
//! - [`RecordPart`] (`record_part.rs`): the one part of another service that keeps opaque bytes in the image (tag 3 and up); who to call after an install and before a freeze.
//!
//! The write job's cell ([`StoreJob`]) is outside the owner: the host hands it out (`Host::job`).
//!
//! The crate stays neutral: the SDK calls are behind [`Host`], which the file implements (`dks/src/glue/host.rs`) and a host test implements over fakes. Everything that reaches the
//! outside goes through [`Env`] (the store listing and reads, the firmware's project list, the log, the clock) and [`Files`](crate::Files) (the store writes).
//!
//! Slots: 0 to 127 are projects; the live mirror 0x80 and -1 mean "no current project". The file of a slot is `projects/<number>-<name>.dkp`, the number being slot + 1 ([`crate::store_name`]).
mod carry;
mod host;
mod manager;
mod module_setting;
mod part;
mod pass;
mod provider;

pub use carry::{EXPORT_MAX as CARRY_MAX, VERSION as CARRY_VERSION};
pub use host::Host;

use crate::current_project::CurrentProject;
use crate::dkp::Image;
use crate::live_watch::LiveWatch;
use crate::module_restore::ModuleRestore;
use crate::project_browser::ProjectBrowser;
use crate::project_work::ProjectWork;
use crate::record_part::RecordPart;

/// `dk_project_status` bits.
pub const ST_FILE: u32 = 1;
pub const ST_DIRTY: u32 = 2;
pub const ST_DEFERRED: u32 = 4;
pub const ST_IGNORED: u32 = 8;

/// The owner: the parts and the host. All-zero bytes are its initial state (the cell is `.bss`).
pub struct ProjectService<H: Host> {
    current: CurrentProject,
    work: ProjectWork,
    restore: ModuleRestore,
    watch: LiveWatch,
    browser: ProjectBrowser,
    part: RecordPart,
    host: H,
}

impl<H: Host> ProjectService<H> {
    /// A service in its initial state over `host`: the same state as all-zero bytes (`tests/state.rs`).
    pub const fn new(host: H) -> ProjectService<H> {
        ProjectService {
            current: CurrentProject::new(),
            work: ProjectWork::new(),
            restore: ModuleRestore::new(),
            watch: LiveWatch::new(),
            browser: ProjectBrowser::new(),
            part: RecordPart::new(),
            host,
        }
    }

    /// The host state.
    pub fn host(&mut self) -> &mut H {
        &mut self.host
    }

    /// The host state, to read.
    pub fn host_ref(&self) -> &H {
        &self.host
    }

    /// The slot of the current project, -1 for none.
    pub fn slot(&self) -> i32 {
        self.current.slot().as_i32()
    }

    /// The live image: the current project's data.
    pub fn live_image(&self) -> &Image {
        self.current.live_image()
    }

    /// The number of images installed so far.
    pub fn epoch(&self) -> u32 {
        self.current.epoch()
    }

    /// The slot and the name of the current project (16 bytes as read), `E_NOT_FOUND` without one (`dk_project_current`).
    pub fn current(&self) -> Result<(u32, [u8; 16]), i32> {
        self.current.current()
    }

    /// `dk_project_status`.
    pub fn status(&self) -> u32 {
        (if self.current.file().is_some() {
            ST_FILE
        } else {
            0
        }) | (if self.current.is_dirty() { ST_DIRTY } else { 0 })
            | (if self.work.is_deferred() {
                ST_DEFERRED
            } else {
                0
            })
            | (if self.current.is_ignored() {
                ST_IGNORED
            } else {
                0
            })
    }

    /// Is the service in a state that a copy can take over: no stage runs, no job is posted and no work waits in the queue?
    pub fn can_carry(&self) -> bool {
        self.work.can_carry(self.host.job())
    }

    /// Is there work in progress (a stage that is not idle, a job that was not taken, a module to restore, a call due to the record part)? For a host test that drives the service by hand.
    pub fn busy(&self) -> bool {
        self.work.busy(self.host.job()) || self.restore.busy() || self.part.is_due()
    }

    // ---- the project scope (UI task) -------------------------------------------------------------------------------------------------

    /// `dk_settings_get` on the project scope: no current project is `E_SET_NOKEY`.
    pub fn scope_get(&self, id: &[u8], key: &[u8], out: &mut [u8]) -> i32 {
        self.current.get(id, key, out)
    }

    /// `dk_settings_put`: no current project is `E_SET_OFF`; a put of the stored value changes nothing and sets no dirty flag.
    pub fn scope_put(&mut self, id: &[u8], key: &[u8], value: &[u8]) -> i32 {
        self.current.put(self.part.room(), id, key, value)
    }

    /// The user removed the module of the file `path` (`SettingsOverlay::module_removed`): the current project lists it no more.
    pub fn module_removed(&mut self, path: &[u8]) {
        let restore = &mut self.restore;
        self.current
            .forget_module(path, &mut |at| restore.entry_left(at));
    }

    /// `dk_settings_remove`.
    pub fn scope_remove(&mut self, id: &[u8], key: &[u8]) -> i32 {
        self.current.remove(id, key)
    }
}
