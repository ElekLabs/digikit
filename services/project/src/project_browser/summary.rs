//! `dk_project_summary`: what a project's `.dkp` holds, as `dk_project_get` hands it out. The layout is the C struct of `<dk/platform/project.h>` (explicit padding, no implicit one).
use crate::current_project::MODULES_MAX;
use crate::env::{ModuleId, ID_MAX};

/// The modules the summary holds: the first page of the project's module list. The C struct `dk_project_summary` has this many entries and cannot grow (an old caller built against it);
/// the rest of the list is `dk_project_modules`, and `ProjectSummary::module_total` says how many there are.
pub const SUMMARY_MODULES: usize = 8;
use crate::bytes_equal::bytes_equal;
use crate::dkp;
use crate::env::Env;

/// `ProjectModule::state`: not known (the card was not looked at).
pub const MODULE_UNKNOWN: u8 = 0;
/// The module is loaded now.
pub const MODULE_LOADED: u8 = 1;

/// One module of the project's module list.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ProjectModule {
    pub id_len: u8,
    pub id: [u8; ID_MAX],
    /// The store hash of the module file at the project's last save.
    pub hash: u32,
    /// The number of settings entries the project holds for this module (at most 255).
    pub settings: u8,
    pub state: u8,
    pub pad: [u8; 2],
}

impl ProjectModule {
    /// The module of a list entry (`id` is not empty and at most `ID_MAX` bytes), with no settings counted and the state not known.
    fn of_entry(id: &[u8], hash: u32) -> ProjectModule {
        let mut module = ProjectModule::EMPTY;
        module.id_len = id.len() as u8;
        let mut i = 0;
        while i < id.len() {
            module.id[i] = id[i];
            i += 1;
        }
        module.hash = hash;
        module
    }

    /// Count the settings entries of `image` that belong to this module.
    fn count_settings(&mut self, image: &[u8]) {
        self.settings = 0;
        for (owner, _key, _value) in dkp::entries(image) {
            if bytes_equal(&self.id[..self.id_len as usize], owner) {
                self.settings = self.settings.saturating_add(1);
            }
        }
    }

    /// `MODULE_LOADED` when a module with this id is loaded now (the runtime's module records, no card access), else `MODULE_UNKNOWN`.
    fn mark_loaded<E: Env + ?Sized>(&mut self, env: &E) {
        self.state = MODULE_UNKNOWN;
        let mut record = 0;
        while record < MODULES_MAX {
            if let Some(loaded) = env.loaded_module(record) {
                if bytes_equal(loaded.id.as_bytes(), &self.id[..self.id_len as usize]) {
                    self.state = MODULE_LOADED;
                }
            }
            record += 1;
        }
    }

    pub const EMPTY: ProjectModule = ProjectModule {
        id_len: 0,
        id: [0; ID_MAX],
        hash: 0,
        settings: 0,
        state: MODULE_UNKNOWN,
        pad: [0; 2],
    };
}

/// The header and the module list of one project.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ProjectSummary {
    pub slot: u8,
    pub name_len: u8,
    pub name: [u8; 16],
    pub pad: [u8; 2],
    /// The stock save stamp of the file.
    pub stamp: u32,
    /// The write counter of the file (0 for a project with no file).
    pub counter: u32,
    /// The entries of `modules` that are filled: the first `SUMMARY_MODULES` modules of the list.
    pub module_count: u8,
    pub pad2: u8,
    /// All the modules of the project's list (`dk_project_modules` gives those past the first page).
    pub module_total: u16,
    pub modules: [ProjectModule; SUMMARY_MODULES],
}

// the C header <dk/platform/project.h> says 8 modules and 31 id bytes
const _: () = assert!(SUMMARY_MODULES == 8 && ID_MAX == 31);
const _: () = assert!(core::mem::size_of::<ProjectModule>() == 40);
const _: () = assert!(core::mem::offset_of!(ProjectModule, hash) == 32);
const _: () = assert!(core::mem::offset_of!(ProjectModule, settings) == 36);
const _: () = assert!(core::mem::offset_of!(ProjectSummary, stamp) == 20);
const _: () = assert!(core::mem::offset_of!(ProjectSummary, module_count) == 28);
const _: () = assert!(core::mem::offset_of!(ProjectSummary, module_total) == 30);
const _: () = assert!(core::mem::offset_of!(ProjectSummary, modules) == 32);
const _: () = assert!(core::mem::size_of::<ProjectSummary>() == 32 + 40 * SUMMARY_MODULES);

impl Default for ProjectSummary {
    fn default() -> Self {
        Self::new()
    }
}

impl ProjectSummary {
    /// All zero: the state of a service that starts.
    pub const fn new() -> ProjectSummary {
        ProjectSummary {
            slot: 0,
            name_len: 0,
            name: [0; 16],
            pad: [0; 2],
            stamp: 0,
            counter: 0,
            module_count: 0,
            pad2: 0,
            module_total: 0,
            modules: [ProjectModule::EMPTY; SUMMARY_MODULES],
        }
    }

    /// Read the summary from the bytes of a `.dkp` image that passed `dkp::check` (or is the live image): the header, the module list and the number of settings entries of each module.
    pub fn read_image(&mut self, image: &[u8], slot: u32, counter: u32) {
        let head = dkp::head_of(image);
        self.slot = slot as u8;
        self.name_len = head.name_len.min(16);
        self.name = head.name;
        self.stamp = head.stamp;
        self.counter = counter;
        self.module_count = 0;
        self.module_total = 0;
        for (id, hash) in dkp::modules(image) {
            if ModuleId::new(id).is_none() {
                continue;
            }
            self.module_total = self.module_total.saturating_add(1);
            let at = self.module_count as usize;
            if at >= SUMMARY_MODULES {
                continue;
            }
            self.modules[at] = ProjectModule::of_entry(id, hash);
            self.modules[at].count_settings(image);
            self.module_count += 1;
        }
        let mut at = self.module_count as usize;
        while at < SUMMARY_MODULES {
            self.modules[at] = ProjectModule::EMPTY;
            at += 1;
        }
    }

    /// A page of the project's module list: the modules from entry `start` on (ids no module can have are not counted, as in the summary) into `out`, each with its settings counted
    /// and its state not known. The number written, and whether the list has more entries after them.
    pub fn read_modules(image: &[u8], start: usize, out: &mut [ProjectModule]) -> (usize, bool) {
        let mut seen = 0;
        let mut written = 0;
        for (id, hash) in dkp::modules(image) {
            if ModuleId::new(id).is_none() {
                continue;
            }
            if seen >= start {
                if written == out.len() {
                    return (written, true);
                }
                out[written] = ProjectModule::of_entry(id, hash);
                out[written].count_settings(image);
                written += 1;
            }
            seen += 1;
        }
        (written, false)
    }

    /// Mark the modules that are loaded now (`MODULE_LOADED`), the others `MODULE_UNKNOWN`: the runtime's module records, no card access.
    pub fn mark_loaded<E: Env + ?Sized>(&mut self, env: &E) {
        let mut at = 0;
        while at < self.module_count as usize {
            self.modules[at].mark_loaded(env);
            at += 1;
        }
    }
}

impl ProjectModule {
    /// `mark_loaded` for a page of modules.
    pub fn mark_all_loaded<E: Env + ?Sized>(page: &mut [ProjectModule], env: &E) {
        let mut at = 0;
        while at < page.len() {
            page[at].mark_loaded(env);
            at += 1;
        }
    }
}
