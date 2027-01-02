//! Host-test fakes of the runtime interfaces, shared by the crate `dkrt` and the service crates (`services/*`).
//!
//! `FakeCore` implements `CoreApi` (interface C) and records the calls a service makes. Its link is the real queue (`dkrt-link`) over a model of
//! `core/dsp-link`. It lives in a crate of its own, below the services and the runtime, so a service crate tests against it without naming the runtime.
extern crate std;
pub mod address_map;
#[cfg(feature = "canvas-driver")]
pub mod canvas_driver;
pub mod contract;
mod declared_fake;
pub mod declared_modules;
pub use declared_fake::DeclaredFake;
use dkrt_abi::binding::TargetId;
use dkrt_abi::declared::{DeclaredEffect, DeclaredMachine, DeclaredPage, DeclaredParameter};
mod driver;
pub mod hook_context;
mod load_scratch;
mod mem_rows;
mod pool;
mod provider_driver;
pub mod routes;
mod service_tables;
mod settle_backing;
mod storage;
mod subject;
use core::cell::{Cell, RefCell};
use dkrt_abi::core_api::{CoreApi, ItemsTooSmall, ModuleFn, ResourceId};
use dkrt_abi::dev_addr::DevAddr;
use dkrt_abi::dsp::DspState;
use dkrt_abi::fw::Fw;
use dkrt_abi::link::{LinkResult, Owner, Sequence, Slot, Stream, Ticket};
use dkrt_abi::provider::ConsumerId;
use dkrt_abi::settings_owner::Owner as SettingsOwner;
use dkrt_abi::settings_refusal::Refusal;
use dkrt_abi::settings_reply::SettingsReply;
use dkrt_abi::settings_scope::Scope;
pub use dkrt_abi::table_place::{ColumnPlace, TablePlace, Vacant};
use dkrt_link::fake::{link, FakeLink};
use dkrt_link::Link;
use dkrt_sdk::api::{JobDoneFn, JobStepFn};
use dkrt_sdk::settings::KEY_MAX;
pub use dkrt_table_fakes::{FakeClock, FakeRows, Write};
use dkrt_tables::{PlatformTables, Row, ServiceTables, TableCall};
pub use dkrt_tables::{Quiet, Readers, TableDesc};
pub use driver::{Driver, Subject};
pub use load_scratch::load_scratch;
pub use mem_rows::MemRows;
pub use provider_driver::{
    provider_contract, start_boxed, start_in_as_service, state_round_trip, OwnerBox, Provided,
    ProviderDriver, Recipe, RowBuilder, Started,
};
pub use service_tables::{rows_after_stop, starting, SERVICE_PACKAGE};
pub use settle_backing::SettleBacking;
use std::boxed::Box;
use std::string::String;
use std::vec::Vec;
pub use storage::FakeStorage;
pub use subject::subject;

/// One call the service made, in order.
#[derive(Clone, Debug, PartialEq)]
pub enum ServiceCall {
    /// A word written to firmware memory by address (`FwMem::wr`): the rows and tables of the image. The fake keeps them (`FwMem::rd` reads them back).
    Wr(u32, u32),
    /// A byte written to firmware memory by address (`FwMem::wr8`).
    Wr8(u32, u8),
    /// A halfword written to firmware memory by address (`FwMem::wr16`, `wr_half`): the low 16 bits of the value.
    Wr16(u32, u16),
    SettingsPut(Vec<u8>, Vec<u8>),
    /// A project-scope write: `<id>/<key>` and the value.
    SettingsProjectPut(Vec<u8>, Vec<u8>),
    Log {
        kind: u16,
        flags: u16,
        args: [u32; 5],
    },
    JobPost {
        owner: u8,
    },
    JobCancel {
        owner: u8,
        id: u32,
    },
    /// `CoreApi::call_module`: the module callback ran as `owner`.
    CallModule {
        owner: u8,
        index: u32,
    },
    Set {
        slot: Slot,
        value: u32,
    },
    /// `CoreApi::link_set_run`: the words that go in one transfer from `slot`.
    SetRun {
        slot: Slot,
        words: Vec<u32>,
    },
    /// `CoreApi::link_forget`: the live values of `count` words from `first` of window `win` were dropped.
    LinkForget {
        win: u32,
        first: u32,
        count: u32,
    },
    /// `CoreApi::table_release`: row `at` of table `handle` was given back.
    TableRelease {
        handle: u32,
        at: u32,
    },
    /// A call of the image's or the firmware's function at `addr` (`FwMem::call`) with its arguments.
    Fw {
        addr: u32,
        args: Vec<usize>,
    },
}

/// The platform facts of a `FakeCore` (`SampleHost`): the sample files in a `FakeStorage`, whether the pool adapter is in the image and whether the
/// samples are files of the store (a DN2) or of the firmware's file system (a DT2). The interrupt mask is a counter: `masked` says how many masks are open, `masks_taken` how many were opened in all.
pub struct FakeHost {
    pub storage: FakeStorage,
    pub pool: Cell<bool>,
    pub in_store: Cell<bool>,
    pub masked: Cell<u32>,
    pub masks_taken: Cell<u32>,
    /// The masks given back at depth 0 since `interrupt_at_restore` (the points where an unmasked CPU takes a pending interrupt), and the interrupt waiting for one.
    restores: Cell<u32>,
    isr: core::cell::RefCell<Option<(u32, std::boxed::Box<dyn FnOnce()>)>>,
}

impl FakeHost {
    pub fn new() -> Self {
        FakeHost {
            storage: FakeStorage::new(),
            pool: Cell::new(true),
            in_store: Cell::new(false),
            masked: Cell::new(0),
            masks_taken: Cell::new(0),
            restores: Cell::new(0),
            isr: core::cell::RefCell::new(None),
        }
    }
}

impl Default for FakeHost {
    fn default() -> Self {
        Self::new()
    }
}

impl FakeHost {
    /// Mask interrupts (a counter: `masked` says how many masks are open); the old status register.
    pub fn mask_irq(&self) -> u32 {
        self.masked.set(self.masked.get() + 1);
        self.masks_taken.set(self.masks_taken.get() + 1);
        0x2700
    }
    pub fn restore_irq(&self, _sr: u32) {
        self.masked.set(self.masked.get() - 1);
        if self.masked.get() != 0 {
            return;
        }
        self.restores.set(self.restores.get() + 1);
        let due = {
            let mut isr = self.isr.borrow_mut();
            match isr.take() {
                Some((at, f)) if at == self.restores.get() => Some(f),
                other => {
                    *isr = other;
                    None
                }
            }
        };
        if let Some(f) = due {
            f();
        }
    }
    /// An interrupt that runs `f` when the `at`-th mask (counted from now) is given back at depth 0: the moment a task switch or an interrupt can fall between two sections. `f` may
    /// mask and give back again (the interrupt handler's own sections).
    pub fn interrupt_at_restore(&self, at: u32, f: impl FnOnce() + 'static) {
        self.restores.set(0);
        *self.isr.borrow_mut() = Some((at, std::boxed::Box::new(f)));
    }
}

/// A job a service posted to the fake core's queue (`FakeCore::job_pump`).
struct FakeJob {
    id: u32,
    owner: u8,
    step: Option<JobStepFn>,
    done: Option<JobDoneFn>,
    ctx: *mut u8,
    cancelled: bool,
    /// The status the last step ended with: `done` is called with it at the next pass.
    ended: Option<i32>,
}

/// What [`FakeCore::journal_start`] records.
struct Journal {
    lines: Vec<String>,
    /// The words of the link's wire listed already.
    wire_seen: usize,
}

/// A core that records what services ask of it. Its link is the real queue over a model of `core/dsp-link` (`link::fake::FakeLink`): the tests read the
/// wire from `link.borrow().t.wire` and let the model's time pass with `pump`.
pub struct FakeCore {
    /// The declarations `declared_machine` and its siblings answer from, by owner (record index + 1); a test inserts them.
    pub declared: RefCell<std::collections::BTreeMap<u8, DeclaredFake>>,
    // the guard shares `addresses` and is bound to this thread (`!Send`, so is the core); fields drop in order, so the guard goes first
    _space: Option<dkrt_abi::dev_addr::SpaceGuard<'static>>,
    /// The device addresses of this core's host memory and code: the space `DevAddr` converts through while this core lives (see [`FakeCore::within`]). A fresh core starts empty, so
    /// the same placing order gives the same addresses.
    addresses: std::rc::Rc<address_map::AddressMap>,
    /// The firmware words written so far, by address.
    pub mem: mem_rows::Memory,
    pub calls: RefCell<Vec<ServiceCall>>,
    /// The ordered record a test asked for with [`FakeCore::journal_start`]; none by default.
    journal: RefCell<Option<Journal>>,
    pub source: Cell<u8>,
    /// What `track_type` answers, by track; -1 for a track a test set none of.
    pub track_types: RefCell<std::collections::BTreeMap<u32, i32>>,
    /// What `parameter_code` answers, by (module, parameter, track); `E_NOT_FOUND` for one a test set none of.
    pub parameter_codes: RefCell<std::collections::BTreeMap<(u32, u32, u32), i32>>,
    /// The test runs on another task than the UI task: the binding reads are refused.
    pub other_task: Cell<bool>,
    /// The module `CoreApi::module_of` names for any context: record index + 1 of the code that runs (0: none).
    pub running: Cell<u8>,
    /// The selection index of the module being loaded (`CoreApi::boot_index`).
    pub boot_index: Cell<u32>,
    /// The range `[first, end)` that reads (`rd`, `rd8`, `rd16`) are allowed in, set with `forbid_reads_outside`; a read of a byte outside it panics. `None` (the default): any read.
    read_range: Cell<Option<(u32, u32)>>,
    /// What `CoreApi::live_op` answers (0: no reload runs).
    pub live_op: Cell<u32>,
    /// The `KEYS` items `CoreApi::header_items` hands out: (selection index, service, kind, keys), one group each. Set with `set_keys`; no entry: none.
    pub keys: RefCell<Vec<(u32, u32, u32, Vec<u32>)>>,
    /// The items of the other tags `CoreApi::header_items` hands out: (selection index, tag, item count, the items' bytes). Set with `set_header_items`.
    pub header_items: RefCell<Vec<(u32, u16, usize, Vec<u8>)>>,
    /// The bytes `CoreApi::legacy_state` hands out; `legacy_state_clear` zeroes them (and answers `legacy_clear_result`).
    pub legacy: Cell<[u8; 32]>,
    pub legacy_clear_result: Cell<i32>,
    /// The units services claimed for modules (`CoreApi::pool_claim`): (resource, module, place), one entry a unit. A claim past `pool_limit` answers `E_PLAN_FIT`, as the runtime does.
    pub pool_claims: RefCell<Vec<(ResourceId, u8, u8)>>,
    /// The limit `pool_claim` enforces for every pool (none: no limit).
    pub pool_limit: Cell<Option<u32>>,
    /// What a device-scope `settings_put` answers (0: stored).
    pub put_result: Cell<i32>,
    /// The device record: stored keys (`Owner::stored_key`) and values.
    pub settings: RefCell<Vec<(Vec<u8>, Vec<u8>)>>,
    /// The values of the current project under `<id>/<key>`; `None` (as at the start): there is no project.
    pub project: RefCell<Option<Entries>>,
    pub link: RefCell<&'static mut Link<FakeLink>>,
    pub name: String,
    /// The info entries `CoreApi::info` hands out, by name hash: the words of each. Empty: the image has no table.
    pub info_tables: Vec<(u32, Vec<u32>)>,
    pub device: u32,
    /// What a call of a firmware function (`FwMem::call`) answers when `on_call` is not set.
    pub fw_result: Cell<usize>,
    /// Runs at every `FwMem::call`, while the arguments (pointers into the caller's frame) are valid: a test reads what the function would have read, and answers.
    pub on_call: RefCell<Option<Box<dyn FnMut(u32, &[usize]) -> usize>>>,
    /// The platform facts (`CoreApi::host`).
    pub host: FakeHost,
    /// The table a service gave (`CoreApi::settings_overlay_set`), null: none.
    pub settings_overlay: Cell<*const dkrt_abi::service::SettingsOverlay>,
    /// The module ids `CoreApi::settings_changed` named, in order.
    pub settings_changed: RefCell<Vec<Vec<u8>>>,
    /// The module ids `CoreApi::reload_when_possible` named, in order.
    pub reload_when_possible: RefCell<Vec<Vec<u8>>>,
    /// What `CoreApi::module_changes_pending` answers.
    pub module_changes_pending: Cell<bool>,
    /// The live jobs asked for (`CoreApi::live`): the op and the path without its NUL, in order.
    pub live_calls: RefCell<Vec<(u32, Vec<u8>)>>,
    /// What `CoreApi::live` answers; `OK` is a queued job: the state reads phase 1 until a test sets `live_job`.
    pub live_result: Cell<i32>,
    /// The words `CoreApi::live_state` reports: phase, result, step, unloaded, op.
    pub live_job: Cell<[u32; 5]>,
    /// The serial of the job `live_job` describes (`CoreApi::live` counts one for each queued job), and the serial and result of the last job that finished.
    pub live_serial: Cell<u32>,
    pub live_done: Cell<(u32, i32)>,
    /// The paths `CoreApi::selection_add` was given, in order, and what it answers.
    pub selection_adds: RefCell<Vec<Vec<u8>>>,
    pub selection_result: Cell<i32>,
    /// The loaded content modules (`CoreApi::module_name` and `module_path`): (id, path), each NUL terminated, by record. Empty: `module_name` answers `name` and no module has a path.
    /// An entry with an empty id is an unloaded record (`unload_module`); `CoreApi::call_module` runs only a callback of a loaded one.
    pub loaded: RefCell<Vec<(Vec<u8>, Vec<u8>)>>,
    /// The callbacks `CoreApi::call_module` was asked to run, in order: (owner, the function's address, the argument's address, index).
    pub module_calls: RefCell<Vec<(u8, usize, usize, u32)>>,
    /// The callbacks `CoreApi::call_module_args` was asked to run, in order: (owner, the function's address, the words).
    pub module_args_calls: RefCell<Vec<(u8, usize, Vec<usize>)>>,
    /// The module code is not code of this process (a test's image holds addresses of a 32-bit machine): `call_module` records the call in `module_calls` and runs nothing.
    module_code_is_fake: Cell<bool>,
    /// The load generation of each record (`CoreApi::load_generation`): `load_module` bumps it.
    generations: RefCell<Vec<u16>>,
    /// The names `CoreApi::module_title` gives, by owner; none set: a file without one.
    pub titles: RefCell<Vec<(u8, Vec<u8>)>>,
    /// The store files `CoreApi::store_find` searches, by path.
    pub store_files: RefCell<Vec<Vec<u8>>>,
    /// What `CoreApi::bindings_revision`, `bindings`, `actions`, `action` and `fire` serve: set with `set_bindings` and `set_actions`, read back with `fired`.
    binding_list: RefCell<FakeBindings>,
    jobs: RefCell<Vec<FakeJob>>,
    next_job: Cell<u32>,
    dsp: *mut DspState,
    tables: RefCell<ServiceTables<'static, MemRows, FakeClock>>,
}

/// The directory and the binding list as a service's host test scripts them.
#[derive(Default)]
struct FakeBindings {
    revision: u32,
    rows: Vec<(u8, dkrt_abi::binding::BindingRow)>,
    refusal: Option<i32>,
    actions: Vec<dkrt_abi::binding::ActionRow>,
    fired: Vec<(dkrt_abi::binding::TargetId, u32, bool)>,
}

/// At least the words of `rows_info` a reader can look at (`dkrt_svc_rows::rows_info::w::WORDS` is 120).
const ROWS_INFO_WORDS: usize = 256;

impl FakeCore {
    /// From now on a read of a byte outside `[first, first + len)` fails the test: a service that is given a damaged module must refuse it without reading past the module's image.
    pub fn forbid_reads_outside(&self, first: u32, len: u32) {
        self.read_range
            .set(Some((first, first.saturating_add(len))));
    }

    /// The word at the even address `a` in the memory map, unchecked.
    fn word_at(&self, a: u32) -> u32 {
        let mem = self.mem.borrow();
        if let Some(w) = mem.get(&a) {
            return *w;
        }
        if a & 3 == 2 {
            // a word that is only 2-byte aligned (the ColdFire target allows it): the low half of one aligned word and the high half of the next
            let hi = mem.get(&(a - 2)).copied().unwrap_or(0);
            let lo = mem.get(&(a + 2)).copied().unwrap_or(0);
            return (hi << 16) | (lo >> 16);
        }
        0
    }

    /// Panics when a read of `len` bytes at `a` leaves the range `forbid_reads_outside` set.
    fn check_read(&self, a: u32, len: u32) {
        if let Some((first, end)) = self.read_range.get() {
            assert!(
                a >= first && u64::from(a) + u64::from(len) <= u64::from(end),
                "a read of {len} byte(s) at {a:#x} is outside the allowed range {first:#x}..{end:#x}"
            );
        }
    }

    /// A file with the name `id` is loaded into record `owner - 1`, as the loader does: the record's load generation changes, so a callback captured from an earlier file is stale.
    pub fn load_module(&self, owner: u8, id: &[u8]) {
        let at = usize::from(owner) - 1;
        let mut loaded = self.loaded.borrow_mut();
        let mut generations = self.generations.borrow_mut();
        if loaded.len() <= at {
            loaded.resize(at + 1, (Vec::new(), Vec::new()));
        }
        if generations.len() <= at {
            generations.resize(at + 1, 0);
        }
        let mut name = id.to_vec();
        name.push(0);
        loaded[at] = (name, vec![0]);
        generations[at] = generations[at].wrapping_add(1);
    }

    /// The module in record `owner - 1` is unloaded: its callbacks are refused.
    pub fn unload_module(&self, owner: u8) {
        if let Some(entry) = self.loaded.borrow_mut().get_mut(usize::from(owner) - 1) {
            *entry = (Vec::new(), Vec::new());
        }
    }

    /// The module at selection index `at` provides these keys of the local record kind `kind` of `service` (`CoreApi::header_items` of the `KEYS` tag, `dkrt_abi::keys::keys_of`).
    pub fn set_keys(&self, at: u32, service: u32, kind: u32, keys: &[u32]) {
        let mut k = self.keys.borrow_mut();
        k.retain(|(a, s, kd, _)| !(*a == at && *s == service && *kd == kind));
        k.push((at, service, kind, keys.to_vec()));
    }

    /// The header table of the module at selection index `at` holds `count` items of tag `tag`, these bytes (`CoreApi::header_items`); a tag set before is replaced.
    pub fn set_header_items(&self, at: u32, tag: u16, count: usize, bytes: &[u8]) {
        let mut items = self.header_items.borrow_mut();
        items.retain(|(a, t, _, _)| !(*a == at && *t == tag));
        items.push((at, tag, count, bytes.to_vec()));
    }

    /// The image has the table `rows_info` with these words (word 0, the magic, and word 1, the version, are set here): `dkrt_svc_rows::rows_info` finds it through `CoreApi::info`.
    pub fn set_rows_info(&mut self, mut table: Vec<u32>) {
        table[0] = 0x524f_5753;
        table[1] = 2;
        // the readers take the words of `dkrt_svc_rows::rows_info::w` through a raw pointer: a test's table shorter than the last word would be read past its end (the heap's
        // next bytes, which differ by allocator and by what ran before), so the words after it are zero
        table.resize(table.len().max(ROWS_INFO_WORDS), 0);
        let hash = fnv1a("rows_info");
        self.info_tables.retain(|(h, _)| *h != hash);
        self.info_tables.push((hash, table));
    }

    /// The image's `rows_info` has these parameter blocks (owner number, first code, rows, template of a free row), in this order: the table is made when the image has none, and a
    /// table a test set before keeps its other words (`dkrt_svc_rows::block::block` finds a block by its owner number).
    pub fn set_rows_blocks(&mut self, blocks: &[(u32, u32, u32, u32)]) {
        let hash = fnv1a("rows_info");
        let mut t = self
            .info_tables
            .iter()
            .find(|(h, _)| *h == hash)
            .map(|(_, t)| t.clone())
            .unwrap_or_else(|| std::vec![0u32; 110]);
        // the words of `dkrt_svc_rows::rows_info::w`: BLOCKS 92, then 4 words for each block
        t[92] = blocks.len() as u32;
        for (i, b) in blocks.iter().enumerate() {
            t[93 + 4 * i..97 + 4 * i].copy_from_slice(&[b.0, b.1, b.2, b.3]);
        }
        self.set_rows_info(t);
    }

    /// The image has the table `lfo_table_info` (core/lfo-table) with `waves` added waves from number `first`, 32 samples a shape, and the entries `set` and `clear` of its two calls:
    /// the lfo service binds it through `CoreApi::info`.
    pub fn set_lfo_table(&mut self, first: u32, waves: u32, set: u32, clear: u32) {
        let hash = fnv1a("lfo_table_info");
        self.info_tables.retain(|(h, _)| *h != hash);
        self.info_tables.push((
            hash,
            std::vec![0x4c46_4f54, 1, first, waves, 32, set, clear],
        ));
    }

    /// The image has the table `dyndsp_info` (the DSP's voice registry and area) with `area_bytes` bytes of area, the first free voice row at `first` and `free` rows
    /// (the magic is set here): the services find it through `CoreApi::info`.
    pub fn set_dyndsp(&mut self, area_bytes: u32, first: u32, free: u32) {
        use dkrt_abi::dsp::{INFO_MAGIC, I_AREA_BYTES, I_DEVICE, I_MAGIC, I_VFIRST, I_VFREE};
        let mut t = std::vec![0u32; 16];
        t[I_MAGIC] = INFO_MAGIC;
        t[I_DEVICE] = self.device;
        t[I_AREA_BYTES] = area_bytes;
        t[I_VFIRST] = first;
        t[I_VFREE] = free;
        let hash = fnv1a("dyndsp_info");
        self.info_tables.retain(|(h, _)| *h != hash);
        self.info_tables.push((hash, t));
    }

    /// The image has the table `dynfx_info` (the effect chain's rows) with the first free row at `first`, `free` rows and the row size of the device: the fx service finds
    /// it through `CoreApi::info`. Set `device` first (the table names it).
    pub fn set_dynfx(&mut self, first: u32, free: u32) {
        use dkrt_abi::dsp::{
            FX_INFO_MAGIC, FX_ROW_WORDS, F_DEVICE, F_FIRST, F_FREE, F_MAGIC, F_WORDS,
        };
        let mut t = std::vec![0u32; 8];
        t[F_MAGIC] = FX_INFO_MAGIC;
        t[F_DEVICE] = self.device;
        t[F_FIRST] = first;
        t[F_FREE] = free;
        t[F_WORDS] = FX_ROW_WORDS;
        let hash = fnv1a("dynfx_info");
        self.info_tables.retain(|(h, _)| *h != hash);
        self.info_tables.push((hash, t));
    }

    /// A core running on the device with runtime id `device`.
    pub fn on_device(device: u32) -> Self {
        let mut core = FakeCore::new();
        core.device = device;
        core
    }

    /// The module code of this core's test is at `range`, addresses of a 32-bit machine: `CoreApi::call_module` records the call in `module_calls` and runs nothing, and a
    /// callback at such an address can be made and listed.
    pub fn fake_module_code(&self, range: core::ops::Range<u32>) {
        self.addresses.fake_code(range);
        self.module_code_is_fake.set(true);
    }

    /// The device addresses of this core's memory and code.
    pub fn addresses(&self) -> &address_map::AddressMap {
        &self.addresses
    }

    /// The address map itself, for an object that ends a placement when it drops.
    pub(crate) fn address_map(&self) -> std::rc::Rc<address_map::AddressMap> {
        self.addresses.clone()
    }

    /// The object `x` has device addresses in this core (a service state a test keeps on the host, not started through a driver): `DevAddr::of_ptr` of any part of it answers. The
    /// object stays where it is while the core lives.
    pub fn place<T>(&self, x: &mut T) -> DevAddr {
        DevAddr::new(
            self.addresses
                .place(x as *mut T as *mut u8, core::mem::size_of::<T>()),
        )
    }

    /// Run `body` with this core's addresses as the space of `DevAddr`: a test with several live cores calls into the service of one of them inside it. The newest core answers
    /// outside any `within`.
    pub fn within<R>(&self, body: impl FnOnce() -> R) -> R {
        self.addresses.with_addresses(body)
    }

    pub fn new() -> Self {
        // zero is every state's valid initial value (the real objects are zeroed statics)
        let dsp: &'static mut DspState = Box::leak(Box::new(unsafe { core::mem::zeroed() }));
        let mem: mem_rows::Memory = Default::default();
        let addresses = std::rc::Rc::new(address_map::AddressMap::new());
        let space = addresses.install_shared();
        FakeCore {
            _space: Some(space),
            addresses,
            declared: Default::default(),
            mem: mem.clone(),
            calls: RefCell::new(Vec::new()),
            journal: RefCell::new(None),
            source: Cell::new(0),
            track_types: Default::default(),
            parameter_codes: Default::default(),
            other_task: Cell::new(false),
            running: Cell::new(0),
            boot_index: Cell::new(u32::MAX),
            read_range: Cell::new(None),
            live_op: Cell::new(0),
            keys: RefCell::new(Vec::new()),
            header_items: RefCell::new(Vec::new()),
            legacy: Cell::new([0; 32]),
            legacy_clear_result: Cell::new(0),
            pool_claims: RefCell::new(Vec::new()),
            pool_limit: Cell::new(None),
            put_result: Cell::new(0),
            settings: RefCell::new(Vec::new()),
            project: RefCell::new(None),
            link: RefCell::new(Box::leak(Box::new(link()))),
            name: String::from("fake\0"),
            info_tables: Vec::new(),
            device: 0,
            fw_result: Cell::new(0),
            on_call: RefCell::new(None),
            host: FakeHost::new(),
            settings_overlay: Cell::new(core::ptr::null()),
            settings_changed: RefCell::new(Vec::new()),
            reload_when_possible: RefCell::new(Vec::new()),
            module_changes_pending: Cell::new(false),
            live_calls: RefCell::new(Vec::new()),
            live_result: Cell::new(0),
            live_job: Cell::new([0; 5]),
            live_serial: Cell::new(0),
            live_done: Cell::new((0, 0)),
            selection_adds: RefCell::new(Vec::new()),
            selection_result: Cell::new(0),
            loaded: RefCell::new(Vec::new()),
            module_calls: RefCell::new(Vec::new()),
            module_args_calls: RefCell::new(Vec::new()),
            module_code_is_fake: Cell::new(false),
            generations: RefCell::new(Vec::new()),
            titles: RefCell::new(Vec::new()),
            store_files: RefCell::new(Vec::new()),
            binding_list: RefCell::new(FakeBindings::default()),
            jobs: RefCell::new(Vec::new()),
            next_job: Cell::new(0),
            dsp,
            tables: RefCell::new(ServiceTables::new(
                PlatformTables::bind_all([]).expect("no tables"),
                MemRows::new(FakeRows::new(0xee), mem),
                FakeClock::default(),
            )),
        }
    }
    /// The bindings `CoreApi::bindings` serves, each with the source kind it is read by, and the revision `bindings_revision` answers. A `refusal` makes `bindings` fail with it.
    pub fn set_bindings(
        &self,
        revision: u32,
        rows: &[(u8, dkrt_abi::binding::BindingRow)],
        refusal: Option<i32>,
    ) {
        let mut b = self.binding_list.borrow_mut();
        b.revision = revision;
        b.rows = rows.to_vec();
        b.refusal = refusal;
    }

    /// The actions of the loaded modules, in load order, as `CoreApi::actions` and `action` serve them and `fire` runs them: a target not listed is gone. Replaces the actions so far.
    pub fn set_actions(&self, rows: &[dkrt_abi::binding::ActionRow]) {
        self.binding_list.borrow_mut().actions = rows.to_vec();
    }

    /// What `CoreApi::fire` ran, in order: the target, the index and whether it was a press.
    pub fn fired(&self) -> Vec<(dkrt_abi::binding::TargetId, u32, bool)> {
        self.binding_list.borrow().fired.clone()
    }

    /// The image has these platform tables over `FakeRows` whose vacant byte is `vacant` (`CoreApi::table*`); the row state blocks are leaked. Replaces the tables so far.
    pub fn set_tables(&self, descs: &[TableDesc], vacant: u8) {
        let bound = descs.iter().map(|d| {
            let rows: &'static mut [Row] =
                Box::leak(std::vec![Row::FREE; d.capacity() as usize].into_boxed_slice());
            (*d, rows)
        });
        *self.tables.borrow_mut() = ServiceTables::new(
            PlatformTables::bind_all(bound).expect("the test tables bind"),
            MemRows::new(FakeRows::new(vacant), self.mem.clone()),
            FakeClock::default(),
        );
    }

    /// The image has the tables `places` describe (`core.place_tables(&[..])`; an image gives them as `TablePlace`s: the rows of `core/rows` say where their arrays are), each placed in the
    /// fake memory with the vacant value of its columns, so a row the table writes is read back by address. A table of no rows is no table. Replaces the tables so far.
    pub fn place_tables(&self, places: &[TablePlace]) {
        let places: Vec<&TablePlace> = places.iter().filter(|p| p.rows != 0).collect();
        let descs: Vec<TableDesc> = places
            .iter()
            .map(|p| {
                let strides: Vec<u16> = p.columns().map(|c| c.stride).collect();
                TableDesc::new(
                    dkrt_abi::provider::name_hash(p.name),
                    p.rows as u16,
                    p.first as u16,
                    dkrt_tables::Readers::UI
                        | dkrt_tables::Readers::TASK
                        | dkrt_tables::Readers::ABOVE_UI,
                    0,
                    0,
                    &strides,
                )
                .expect("the table's descriptor")
            })
            .collect();
        self.set_tables(&descs, 0);
        for (d, p) in descs.iter().zip(&places) {
            let columns: Vec<ColumnPlace> = p.columns().copied().collect();
            self.place_table(d, &columns);
        }
    }

    /// The parameter tables of the image as `blocks` gives them (`core.place_param_blocks(dkrt_svc_rows::param_blocks)`): [`place_tables`](Self::place_tables) of what the
    /// `rows_info` of this fake says.
    pub fn place_param_blocks<const N: usize>(
        &self,
        blocks: impl FnOnce(&FakeCore) -> [TablePlace; N],
    ) {
        self.place_tables(&blocks(self));
    }

    /// Runs `f` as the service that is starting (`begin_start` .. `end_start`): `CoreApi::table` answers only there.
    pub fn as_service<R>(&self, f: impl FnOnce() -> R) -> R {
        starting(self, f)
    }

    /// Place table `d` in the fake memory: its writes land at `columns` as they would in firmware memory (see [`MemRows`]). The table must be one of `set_tables`.
    pub fn place_table(&self, d: &TableDesc, columns: &[ColumnPlace]) {
        self.tables.borrow_mut().writer_mut().place(d, columns);
    }

    /// The tables of the image: the lifecycle's verbs (`begin_start`, `vacate`, `sweep`, `quiet`), the rows written (`writer`) and the UI passes (`clock`).
    pub fn tables(&self) -> core::cell::RefMut<'_, ServiceTables<'static, MemRows, FakeClock>> {
        self.tables.borrow_mut()
    }

    pub fn calls(&self) -> Vec<ServiceCall> {
        self.calls.borrow().clone()
    }
    /// One UI pass and one worker step, as the runtime's job queue runs them: a job whose last step ended, or that was cancelled, gets its `done` (status
    /// or `JOB_E_CANCELLED`) and leaves the queue; then the first job left runs one step (it stays while the step returns 1). A `done` may post a job.
    pub unsafe fn job_pump(&self) {
        let ended: Vec<FakeJob> = {
            let mut jobs = self.jobs.borrow_mut();
            let (out, keep): (Vec<FakeJob>, Vec<FakeJob>) = jobs
                .drain(..)
                .partition(|j| j.ended.is_some() || j.cancelled);
            *jobs = keep;
            out
        };
        for j in ended {
            if let Some(done) = j.done {
                done(
                    j.ctx,
                    j.ended.unwrap_or(dkrt_abi::core_api::JOB_E_CANCELLED),
                );
            }
        }
        let first = self.jobs.borrow().first().map(|j| (j.id, j.step, j.ctx));
        if let Some((id, Some(step), ctx)) = first {
            let r = step(ctx);
            if r != 1 {
                if let Some(j) = self.jobs.borrow_mut().iter_mut().find(|j| j.id == id) {
                    j.ended = Some(r);
                }
            }
        }
    }
    /// The jobs still queued.
    pub fn jobs_queued(&self) -> usize {
        self.jobs.borrow().len()
    }
    fn rec(&self, c: ServiceCall) {
        if matches!(
            c,
            ServiceCall::Log { .. }
                | ServiceCall::SettingsPut(..)
                | ServiceCall::SettingsProjectPut(..)
                | ServiceCall::LinkForget { .. }
        ) {
            self.note(|| std::format!("{c:?}"));
        }
        self.calls.borrow_mut().push(c);
    }

    /// Start a record of what reaches the DSP link, the log and the settings, in one order: each word on the wire (window, word, bytes) before the call that follows
    /// it, each `log`, each write of a setting and each read of the settings or of the legacy state.
    pub fn journal_start(&self) {
        let wire_seen = self.link.borrow().t.wire.len();
        *self.journal.borrow_mut() = Some(Journal {
            lines: Vec::new(),
            wire_seen,
        });
    }

    /// The lines recorded since the last call (the words still to be listed included); empty without [`FakeCore::journal_start`].
    pub fn journal_take(&self) -> Vec<String> {
        self.note_wire();
        self.journal
            .borrow_mut()
            .as_mut()
            .map_or_else(Vec::new, |j| core::mem::take(&mut j.lines))
    }

    fn note_wire(&self) {
        if let Some(j) = self.journal.borrow_mut().as_mut() {
            let link = self.link.borrow();
            for w in &link.t.wire[j.wire_seen..] {
                j.lines
                    .push(std::format!("wire {} {:#x} {:02x?}", w.win, w.dst, w.bytes));
            }
            j.wire_seen = link.t.wire.len();
        }
    }

    fn note(&self, line: impl FnOnce() -> String) {
        self.note_wire();
        if let Some(j) = self.journal.borrow_mut().as_mut() {
            j.lines.push(line());
        }
    }
    /// The two bytes of `v` at `a` (high byte first) into the words that hold them; one recorded call.
    fn put16(&self, a: u32, v: u32) {
        self.put_byte(a, v >> 8);
        self.put_byte(a + 1, v);
        self.rec(ServiceCall::Wr16(a, v as u16));
    }
    /// The low byte of `v` into the word that holds the byte at `a`.
    fn put_byte(&self, a: u32, v: u32) {
        let shift = 8 * (3 - (a & 3));
        let mut m = self.mem.borrow_mut();
        let w = m.entry(a & !3).or_insert(0);
        *w = (*w & !(0xff << shift)) | ((v & 0xff) << shift);
    }
}

impl dkrt_abi::mem::FwMem for FakeCore {
    unsafe fn rd(&self, a: u32) -> u32 {
        // the target reads a word at an even address only; an odd one is a bug of the caller, not a zero
        assert!(a & 1 == 0, "a word read at the odd address {a:#x}");
        self.check_read(a, 4);
        self.word_at(a)
    }
    unsafe fn wr(&self, a: u32, v: u32) {
        self.mem.borrow_mut().insert(a, v);
        self.rec(ServiceCall::Wr(a, v));
    }
    /// The memory is a map of big-endian words by aligned address: a byte is part of the word at `a & !3`.
    unsafe fn rd8(&self, a: u32) -> u32 {
        self.check_read(a, 1);
        (self.word_at(a & !3) >> (8 * (3 - (a & 3)))) & 0xff
    }
    unsafe fn wr8(&self, a: u32, v: u32) {
        self.put_byte(a, v);
        self.rec(ServiceCall::Wr8(a, v as u8));
    }
    unsafe fn rd16(&self, a: u32) -> i32 {
        self.check_read(a, 2);
        ((((self.rd8(a) << 8) | self.rd8(a + 1)) as u16) as i16) as i32
    }
    unsafe fn wr16(&self, a: u32, v: i32) {
        self.put16(a, v as u32);
    }
    unsafe fn wr_half(&self, a: u32, v: u32) {
        self.put16(a, v);
    }
    unsafe fn call(&self, a: u32, args: &[usize]) -> usize {
        if a == 0 {
            return 0;
        }
        self.rec(ServiceCall::Fw {
            addr: a,
            args: args.to_vec(),
        });
        match self.on_call.borrow_mut().as_mut() {
            Some(f) => f(a, args),
            None => self.fw_result.get(),
        }
    }
}

/// The keys and values of a store.
pub type Entries = Vec<(Vec<u8>, Vec<u8>)>;

fn stored_key(owner: SettingsOwner, key: &[u8]) -> Result<Vec<u8>, Refusal> {
    let mut out = [0u8; KEY_MAX];
    let n = owner.stored_key(key, &mut out);
    n.map(|n| out[..n].to_vec())
        .ok_or(Refusal::Store(dkrt_sdk::proto::E_SET_KEY))
}

/// The key a project files the setting under: `<id>/<key>`.
fn filed_key(owner: SettingsOwner, key: &[u8]) -> Result<Vec<u8>, Refusal> {
    let id = owner.project_id().ok_or(Refusal::Scope)?;
    Ok([id, b"/", key].concat())
}

fn entry<'a>(entries: &'a Entries, key: &[u8]) -> Option<&'a Vec<u8>> {
    entries.iter().find(|(k, _)| k == key).map(|(_, v)| v)
}

fn set_entry(entries: &mut Entries, key: &[u8], value: &[u8]) {
    entries.retain(|(k, _)| k != key);
    entries.push((key.to_vec(), value.to_vec()));
}

/// A store's answer to a read of `value` into `out`.
fn read(value: Option<&Vec<u8>>, out: &mut [u8]) -> Result<u32, Refusal> {
    use dkrt_sdk::proto::{E_SET_NOKEY, E_SET_VALUE};
    let value = value.ok_or(Refusal::Store(E_SET_NOKEY))?;
    let to = out
        .get_mut(..value.len())
        .ok_or(Refusal::Store(E_SET_VALUE))?;
    to.copy_from_slice(value);
    Ok(value.len() as u32)
}

impl FakeCore {
    fn get_value(&self, owner: SettingsOwner, key: &[u8], out: &mut [u8]) -> Result<u32, Refusal> {
        let stored = stored_key(owner, key)?;
        self.note_read(&stored);
        if let Some(found) = self.project_entry(owner, key) {
            return read(Some(&found), out);
        }
        read(entry(&self.settings.borrow(), &stored), out)
    }
    fn get_value_from(
        &self,
        scope: Scope,
        owner: SettingsOwner,
        key: &[u8],
        out: &mut [u8],
    ) -> Result<u32, Refusal> {
        if !owner.allows(scope) {
            return Err(Refusal::Scope);
        }
        let stored = stored_key(owner, key)?;
        self.note_read(&stored);
        match scope {
            Scope::Project => read(self.project_entry(owner, key).as_ref(), out),
            Scope::Device => read(entry(&self.settings.borrow(), &stored), out),
        }
    }
    fn put_value(
        &self,
        scope: Scope,
        owner: SettingsOwner,
        key: &[u8],
        value: &[u8],
    ) -> Result<(), Refusal> {
        if !owner.allows(scope) {
            return Err(Refusal::Scope);
        }
        let stored = stored_key(owner, key)?;
        match scope {
            Scope::Project => {
                let mut project = self.project.borrow_mut();
                let entries = project.as_mut().ok_or(Refusal::NoProject)?;
                let key = filed_key(owner, key)?;
                self.rec(ServiceCall::SettingsProjectPut(key.clone(), value.to_vec()));
                set_entry(entries, &key, value);
                Ok(())
            }
            Scope::Device => {
                self.rec(ServiceCall::SettingsPut(stored.clone(), value.to_vec()));
                Refusal::of_status(self.put_result.get())?;
                set_entry(&mut self.settings.borrow_mut(), &stored, value);
                Ok(())
            }
        }
    }
    /// A read of a setting in the journal, by the key the device stores.
    fn note_read(&self, stored: &[u8]) {
        self.note(|| std::format!("SettingsGet({stored:?})"));
    }
    fn project_entry(&self, owner: SettingsOwner, key: &[u8]) -> Option<Vec<u8>> {
        let key = filed_key(owner, key).ok()?;
        entry(self.project.borrow().as_ref()?, &key).cloned()
    }
}

impl CoreApi for FakeCore {
    fn declared_machine(&self, owner: u8, index: u32, out: &mut DeclaredMachine) -> i32 {
        let all = self.declared.borrow();
        declared_fake::copy(all.get(&owner).map(|d| &d.machines[..]), index, out)
    }
    fn declared_effect(&self, owner: u8, index: u32, out: &mut DeclaredEffect) -> i32 {
        let all = self.declared.borrow();
        declared_fake::copy(all.get(&owner).map(|d| &d.effects[..]), index, out)
    }
    fn declared_parameter(&self, owner: u8, index: u32, out: &mut DeclaredParameter) -> i32 {
        let all = self.declared.borrow();
        declared_fake::copy(all.get(&owner).map(|d| &d.parameters[..]), index, out)
    }
    fn declared_page(&self, owner: u8, index: u32, out: &mut DeclaredPage) -> i32 {
        let all = self.declared.borrow();
        declared_fake::copy(all.get(&owner).map(|d| &d.pages[..]), index, out)
    }
    // ---- the platform tables (the real `ServiceTables` over `FakeRows`)
    fn table(&self, name: u32) -> i32 {
        self.tables.borrow_mut().call(TableCall::Open { name })
    }
    fn table_info(&self, handle: u32) -> Result<dkrt_abi::table_info::TableInfo, i32> {
        self.tables
            .borrow_mut()
            .info(dkrt_tables::TableHandle::from_wire(handle))
            .map_err(|e| e.status())
    }
    fn table_add(&self, handle: u32, consumer: u8, key: u32, row: &[u8]) -> i32 {
        self.tables.borrow_mut().call(TableCall::Add {
            handle,
            consumer,
            key,
            row,
        })
    }
    fn table_add_at(&self, handle: u32, at: u32, consumer: u8, key: u32, row: &[u8]) -> i32 {
        self.tables.borrow_mut().call(TableCall::AddAt {
            handle,
            at,
            consumer,
            key,
            row,
        })
    }
    fn table_hold(&self, handle: u32, at: u32, key: u32, row: &[u8]) -> i32 {
        self.tables.borrow_mut().call(TableCall::Hold {
            handle,
            at,
            key,
            row,
        })
    }
    fn table_hold_free(&self, handle: u32, key: u32, row: &[u8]) -> i32 {
        self.tables
            .borrow_mut()
            .call(TableCall::HoldFree { handle, key, row })
    }
    fn table_park(&self, handle: u32, at: u32, row: &[u8]) -> i32 {
        self.tables
            .borrow_mut()
            .call(TableCall::Park { handle, at, row })
    }
    fn table_put(&self, handle: u32, at: u32, column: u8, bytes: &[u8]) -> i32 {
        self.tables.borrow_mut().call(TableCall::Put {
            handle,
            at,
            column,
            bytes,
        })
    }
    fn table_read(&self, handle: u32, at: u32, column: u8, out: &mut [u8]) -> i32 {
        self.tables
            .borrow_mut()
            .read(dkrt_tables::TableHandle::from_wire(handle), at, column, out)
            .map_or_else(|e| e.status(), |()| dkrt_sdk::OK)
    }
    fn pool_claim(&self, of: ResourceId, module: ConsumerId, place: u8) -> i32 {
        let claim = (of, module.get(), place);
        let mut claims = self.pool_claims.borrow_mut();
        if claims.contains(&claim) {
            return dkrt_sdk::OK;
        }
        let held = claims.iter().filter(|c| c.0 == of).count() as u32;
        if self.pool_limit.get().is_some_and(|l| held >= l) {
            return dkrt_sdk::E_PLAN_FIT;
        }
        claims.push(claim);
        dkrt_sdk::OK
    }
    fn pool_release(&self, of: ResourceId, module: ConsumerId, place: u8) -> i32 {
        let mut claims = self.pool_claims.borrow_mut();
        if let Some(i) = claims.iter().position(|&c| c == (of, module.get(), place)) {
            claims.remove(i);
        }
        dkrt_sdk::OK
    }
    fn table_release(&self, handle: u32, at: u32) -> i32 {
        self.rec(ServiceCall::TableRelease { handle, at });
        self.tables
            .borrow_mut()
            .call(TableCall::Release { handle, at })
    }
    fn table_row(&self, handle: u32, key: u32) -> i32 {
        self.tables
            .borrow_mut()
            .call(TableCall::Row { handle, key })
    }
    fn table_consumer(&self, handle: u32, at: u32) -> u8 {
        self.tables
            .borrow_mut()
            .call(TableCall::Consumer { handle, at })
            .max(0) as u8
    }
    fn boot_index(&self) -> u32 {
        self.boot_index.get()
    }
    fn live_op(&self) -> u32 {
        self.live_op.get()
    }
    fn header_items(&self, at: u32, tag: u16, out: &mut [u8]) -> Result<usize, ItemsTooSmall> {
        let (count, bytes) = if tag == dkheader::tag::KEYS {
            let mut bytes = Vec::new();
            let mut count = 0;
            for (a, service, kind, keys) in self.keys.borrow().iter() {
                if *a == at {
                    for word in [*service, *kind, keys.len() as u32] {
                        bytes.extend_from_slice(&word.to_be_bytes());
                    }
                    for key in keys {
                        bytes.extend_from_slice(&key.to_be_bytes());
                    }
                    count += 1;
                }
            }
            (count, bytes)
        } else {
            match self
                .header_items
                .borrow()
                .iter()
                .find(|(a, t, _, _)| *a == at && *t == tag)
            {
                Some((_, _, count, bytes)) => (*count, bytes.clone()),
                None => (0, Vec::new()),
            }
        };
        if bytes.len() > out.len() {
            return Err(ItemsTooSmall);
        }
        out[..bytes.len()].copy_from_slice(&bytes);
        Ok(count)
    }
    fn legacy_state(&self) -> [u8; 32] {
        self.note(|| "legacy_state".into());
        self.legacy.get()
    }
    unsafe fn legacy_state_clear(&self) -> i32 {
        self.note(|| "legacy_state_clear".into());
        let r = self.legacy_clear_result.get();
        if r == 0 {
            self.legacy.set([0; 32]);
        }
        r
    }
    fn device_id(&self) -> u32 {
        self.device
    }
    unsafe fn module_name(&self, owner: u8) -> *const u8 {
        match self.loaded.borrow().get((owner as usize).wrapping_sub(1)) {
            Some((id, _)) => id.as_ptr(),
            None => self.name.as_ptr(),
        }
    }
    fn module_title(
        &self,
        owner: u8,
        out: &mut [u8; dkrt_abi::core_api::MODULE_TITLE_BYTES],
    ) -> bool {
        let titles = self.titles.borrow();
        let Some((_, name)) = titles.iter().find(|(of, _)| *of == owner) else {
            return false;
        };
        *out = [0; dkrt_abi::core_api::MODULE_TITLE_BYTES];
        out[..name.len()].copy_from_slice(name);
        true
    }
    unsafe fn module_path(&self, owner: u8) -> *const u8 {
        match self.loaded.borrow().get((owner as usize).wrapping_sub(1)) {
            Some((_, path)) => path.as_ptr(),
            None => core::ptr::null(),
        }
    }
    unsafe fn store_find(&self, dir: &[u8], name: &[u8], out: &mut [u8; 64]) -> i32 {
        for p in self.store_files.borrow().iter() {
            let last = p.rsplit(|c| *c == b'/').next().unwrap_or(p);
            if p.starts_with(dir) && last == name {
                *out = [0; 64];
                out[..p.len()].copy_from_slice(p);
                return p.len() as i32;
            }
        }
        dkrt_sdk::E_NOT_FOUND
    }
    unsafe fn module_of(&self, _ctx: *const u8) -> u8 {
        self.running.get()
    }
    unsafe fn storage_stat(&self, root: u32, path: &[u8]) -> Result<dkrt_abi::storage::Stat, i32> {
        use dkrt_abi::storage::Storage;
        self.host.storage.stat(root, path)
    }
    unsafe fn storage_stat_head(
        &self,
        root: u32,
        path: &[u8],
        head: &mut [u8; 64],
    ) -> Result<(dkrt_abi::storage::Stat, usize), i32> {
        use dkrt_abi::storage::Storage;
        self.host.storage.stat_head(root, path, head)
    }
    fn irq_mask(&self) -> u32 {
        self.host.mask_irq()
    }
    fn irq_restore(&self, sr: u32) {
        self.host.restore_irq(sr)
    }
    unsafe fn settings_get(
        &self,
        owner: &SettingsOwner,
        key: &[u8],
        out: &mut [u8],
    ) -> SettingsReply {
        SettingsReply::of(self.get_value(*owner, key, out))
    }
    unsafe fn settings_get_from(
        &self,
        scope: Scope,
        owner: &SettingsOwner,
        key: &[u8],
        out: &mut [u8],
    ) -> SettingsReply {
        SettingsReply::of(self.get_value_from(scope, *owner, key, out))
    }
    unsafe fn settings_put(
        &self,
        scope: Scope,
        owner: &SettingsOwner,
        key: &[u8],
        value: &[u8],
    ) -> SettingsReply {
        SettingsReply::of(self.put_value(scope, *owner, key, value).map(|()| 0))
    }
    unsafe fn settings_overlay_set(&self, overlay: *const dkrt_abi::service::SettingsOverlay) {
        self.settings_overlay.set(overlay);
    }
    unsafe fn reload_when_possible(&self, id: &[u8]) {
        self.reload_when_possible.borrow_mut().push(id.to_vec());
    }
    unsafe fn module_changes_pending(&self) -> bool {
        self.module_changes_pending.get()
    }
    unsafe fn settings_changed(&self, id: &[u8]) {
        self.settings_changed.borrow_mut().push(id.to_vec());
    }
    unsafe fn live(&self, op: u32, path: *const u8) -> i32 {
        let n = (0..64).take_while(|i| *path.add(*i) != 0).count();
        self.live_calls
            .borrow_mut()
            .push((op, core::slice::from_raw_parts(path, n).to_vec()));
        let r = self.live_result.get();
        if r == 0 {
            let [phase, result, ..] = self.live_job.get();
            if phase == 2 {
                self.live_done.set((self.live_serial.get(), result as i32));
            }
            self.live_serial.set(self.live_serial.get() + 1);
            self.live_job.set([1, 0, 1, 0, op]);
        }
        r
    }
    unsafe fn selection_add(&self, path: &[u8]) -> i32 {
        self.selection_adds.borrow_mut().push(path.to_vec());
        self.selection_result.get()
    }
    unsafe fn live_state(&self) -> dkrt_sdk::DkrtLive {
        let [phase, result, step, unloaded, op] = self.live_job.get();
        dkrt_sdk::DkrtLive {
            phase,
            result: result as i32,
            step,
            unloaded,
            op,
            serial: self.live_serial.get(),
            done_serial: if phase == 2 {
                self.live_serial.get()
            } else {
                self.live_done.get().0
            },
            done_result: if phase == 2 {
                result as i32
            } else {
                self.live_done.get().1
            },
        }
    }
    unsafe fn log(&self, kind: u16, flags: u16, args: [u32; 5]) {
        self.rec(ServiceCall::Log { kind, flags, args })
    }
    fn current_source(&self) -> u8 {
        self.source.get()
    }
    fn track_type(&self, track: u32) -> i32 {
        self.track_types.borrow().get(&track).copied().unwrap_or(-1)
    }
    fn parameter_code(&self, target: TargetId, track: u32) -> i32 {
        self.parameter_codes
            .borrow()
            .get(&(target.module.0, target.item.0, track))
            .copied()
            .unwrap_or(dkrt_sdk::E_NOT_FOUND)
    }
    fn load_generation(&self, owner: u8) -> u16 {
        let at = usize::from(owner).wrapping_sub(1);
        self.generations.borrow().get(at).copied().unwrap_or(0)
    }
    /// As the core does: refused (`E_NOT_FOUND`, nothing runs) for an owner that is not loaded or holds a file of another generation; otherwise runs the callback with `source`
    /// set to `owner` and restores it after.
    unsafe fn call_module(
        &self,
        owner: u8,
        generation: u16,
        f: ModuleFn,
        arg: *mut u8,
        index: u32,
    ) -> i32 {
        let at = usize::from(owner).wrapping_sub(1);
        let loaded = self
            .loaded
            .borrow()
            .get(at)
            .is_some_and(|(id, _)| !id.is_empty());
        if !loaded || self.load_generation(owner) != generation {
            return dkrt_sdk::E_NOT_FOUND;
        }
        self.rec(ServiceCall::CallModule { owner, index });
        self.module_calls
            .borrow_mut()
            .push((owner, (f as *const ()).addr(), arg.addr(), index));
        if self.module_code_is_fake.get() {
            return dkrt_sdk::OK;
        }
        let prev = self.source.replace(owner);
        f(arg, index);
        self.source.set(prev);
        dkrt_sdk::OK
    }
    /// As `call_module`, for a callback of two or three words: the call is recorded in `module_args_calls`, and runs unless the module code is fake.
    unsafe fn call_module_args(
        &self,
        owner: u8,
        generation: u16,
        f: *const (),
        args: &[*const u8],
    ) -> i32 {
        if !(2..=3).contains(&args.len()) {
            return dkrt_sdk::E_RANGE;
        }
        let at = usize::from(owner).wrapping_sub(1);
        let loaded = self
            .loaded
            .borrow()
            .get(at)
            .is_some_and(|(id, _)| !id.is_empty());
        if !loaded || self.load_generation(owner) != generation {
            return dkrt_sdk::E_NOT_FOUND;
        }
        self.module_args_calls.borrow_mut().push((
            owner,
            f.addr(),
            args.iter().map(|a| a.addr()).collect(),
        ));
        if self.module_code_is_fake.get() {
            return dkrt_sdk::OK;
        }
        let prev = self.source.replace(owner);
        if let [a, b, c] = *args {
            // ast-grep-ignore: no-raw-device-address -- a function pointer passed as *const () back to its type: no word, no device address
            let f: unsafe extern "C" fn(*const u8, *const u8, *const u8) = core::mem::transmute(f);
            f(a, b, c);
        } else {
            // ast-grep-ignore: no-raw-device-address -- a function pointer passed as *const () back to its type: no word, no device address
            let f: unsafe extern "C" fn(*const u8, *const u8) = core::mem::transmute(f);
            f(args[0], args[1]);
        }
        self.source.set(prev);
        dkrt_sdk::OK
    }
    unsafe fn job_post(
        &self,
        owner: u8,
        step: Option<JobStepFn>,
        done: Option<JobDoneFn>,
        ctx: *mut u8,
    ) -> i32 {
        self.rec(ServiceCall::JobPost { owner });
        let id = self.next_job.get() + 1;
        self.next_job.set(id);
        self.jobs.borrow_mut().push(FakeJob {
            id,
            owner,
            step,
            done,
            ctx,
            cancelled: false,
            ended: None,
        });
        id as i32
    }
    unsafe fn job_cancel(&self, owner: u8, id: u32) -> i32 {
        self.rec(ServiceCall::JobCancel { owner, id });
        match self
            .jobs
            .borrow_mut()
            .iter_mut()
            .find(|j| j.id == id && j.owner == owner)
        {
            Some(j) => {
                j.cancelled = true;
                0
            }
            None => 0,
        }
    }
    fn bindings_revision(&self) -> u32 {
        self.binding_list.borrow().revision
    }
    fn bindings(
        &self,
        kind: u8,
        from: u32,
        out: &mut [dkrt_abi::binding::BindingRow],
    ) -> Result<usize, i32> {
        let b = self.binding_list.borrow();
        if let Some(status) = b.refusal {
            return Err(status);
        }
        let rows = b
            .rows
            .iter()
            .filter(|(k, _)| *k == kind)
            .skip(from as usize);
        let mut n = 0;
        for (slot, (_, row)) in out.iter_mut().zip(rows) {
            *slot = *row;
            n += 1;
        }
        Ok(n)
    }
    fn actions(&self, from: u32, out: &mut [dkrt_abi::binding::ActionRow]) -> Result<usize, i32> {
        if self.other_task.get() {
            return Err(dkrt_sdk::E_CONTEXT);
        }
        let b = self.binding_list.borrow();
        let mut n = 0;
        for (slot, row) in out.iter_mut().zip(b.actions.iter().skip(from as usize)) {
            *slot = *row;
            n += 1;
        }
        Ok(n)
    }
    fn action(
        &self,
        target: dkrt_abi::binding::TargetId,
        out: &mut dkrt_abi::binding::ActionInfo,
    ) -> i32 {
        match self
            .binding_list
            .borrow()
            .actions
            .iter()
            .find(|a| a.target == target)
        {
            Some(a) => {
                *out = dkrt_abi::binding::ActionInfo {
                    scope: a.scope,
                    label: a.label,
                };
                dkrt_sdk::OK
            }
            None => dkrt_sdk::E_NOT_FOUND,
        }
    }
    fn fire(&self, target: dkrt_abi::binding::TargetId, index: u32, down: bool) -> i32 {
        let mut b = self.binding_list.borrow_mut();
        if !b.actions.iter().any(|a| a.target == target) {
            return dkrt_sdk::E_NOT_FOUND;
        }
        b.fired.push((target, index, down));
        dkrt_sdk::OK
    }
    fn dsp(&self) -> &'static mut DspState {
        unsafe { &mut *self.dsp }
    }
    unsafe fn info(&self, name_hash: u32) -> *const u32 {
        self.info_tables
            .iter()
            .find(|(h, _)| *h == name_hash)
            .map_or(core::ptr::null(), |(_, w)| w.as_ptr())
    }
    fn link_set(&self, slot: Slot, value: u32) {
        self.rec(ServiceCall::Set { slot, value });
        self.link.borrow_mut().set(slot, value)
    }
    fn link_set_run(&self, slot: Slot, words: &[u32]) {
        self.rec(ServiceCall::SetRun {
            slot,
            words: words.to_vec(),
        });
        self.link.borrow_mut().set_run(slot, words)
    }
    fn link_confirmed(&self, slot: Slot) -> Option<u32> {
        self.link.borrow().confirmed(slot)
    }
    fn link_errors(&self) -> u32 {
        self.link.borrow().errors()
    }
    fn link_forget(&self, win: u32, first: u32, count: u32) {
        self.rec(ServiceCall::LinkForget { win, first, count });
        self.link.borrow_mut().forget(win, first, count)
    }
    unsafe fn link_submit(&self, owner: Owner, stream: &Stream) -> Option<Ticket> {
        self.link.borrow_mut().submit(owner, stream)
    }
    fn link_result(&self, t: Ticket) -> LinkResult {
        self.link.borrow_mut().result(t)
    }
    unsafe fn link_drain(&self, owner: Owner) -> bool {
        self.link.borrow_mut().drain(owner)
    }
    unsafe fn link_run(&self, owner: Owner, seq: &Sequence) -> bool {
        self.link.borrow_mut().run(owner, seq)
    }
}

/// One call a service made on the firmware's parameter page, in order.
#[derive(Clone, Debug, PartialEq)]
pub enum FwCall {
    PageValue {
        view: usize,
        code: u32,
    },
    Object {
        view: usize,
        code: u32,
        track: u32,
    },
    Store {
        obj: usize,
        code: u32,
        raw: i32,
        track: u32,
    },
    ViewTrack {
        track_ref: usize,
    },
    ParamCode {
        view: usize,
        enc: u32,
    },
}

/// A firmware page that records what a service asks of it (`Fw`). The answers are fields: a test sets them with struct update syntax.
pub struct FakeFw {
    /// A mode key (FUNC, a trig or track mode) is held.
    pub held: bool,
    /// `object` finds no parameter object (answers 0).
    pub no_object: bool,
    /// What `page_value` answers.
    pub page_value: i32,
    /// What `view_track` answers.
    pub track: u32,
    /// What `param_code` answers.
    pub param_code: i32,
    pub calls: RefCell<Vec<FwCall>>,
}

impl Default for FakeFw {
    fn default() -> Self {
        FakeFw {
            held: false,
            no_object: false,
            page_value: 0x0500,
            track: 0,
            param_code: -1,
            calls: RefCell::new(Vec::new()),
        }
    }
}

impl FakeFw {
    pub fn calls(&self) -> Vec<FwCall> {
        self.calls.borrow().clone()
    }
    fn rec(&self, c: FwCall) {
        self.calls.borrow_mut().push(c);
    }
}

impl Fw for FakeFw {
    fn mode_key_held(&self) -> bool {
        self.held
    }
    fn leaves_turn_to_stock(&self) -> bool {
        false
    }
    fn page_value(&self, view: usize, code: u32) -> i32 {
        self.rec(FwCall::PageValue { view, code });
        self.page_value
    }
    fn object(&self, view: usize, code: u32, track: u32) -> usize {
        self.rec(FwCall::Object { view, code, track });
        if self.no_object {
            0
        } else {
            0x7000
        }
    }
    fn store(&self, obj: usize, code: u32, raw: i32, track: u32) {
        self.rec(FwCall::Store {
            obj,
            code,
            raw,
            track,
        });
    }
    fn sound_value(&self, _: usize, _: u32) -> i32 {
        self.page_value
    }
    fn store_base(&self, obj: usize, code: u32, raw: i32, track: u32) {
        self.store(obj, code, raw, track);
    }
    fn view_track(&self, track_ref: usize) -> u32 {
        self.rec(FwCall::ViewTrack { track_ref });
        self.track
    }
    fn param_code(&self, view: usize, enc: u32) -> i32 {
        self.rec(FwCall::ParamCode { view, enc });
        self.param_code
    }
}

/// `dkheader::name_hash`: FNV-1a 32 of a name.
fn fnv1a(name: &str) -> u32 {
    let mut h: u32 = 0x811c_9dc5;
    for b in name.bytes() {
        h ^= b as u32;
        h = h.wrapping_mul(0x0100_0193);
    }
    h
}
