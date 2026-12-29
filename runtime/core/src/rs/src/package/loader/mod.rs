//! The `.dkm` loader (docs/design/digikit-dkm.md). Every check runs before anything is written to the arena.

use crate::package::admission::Admission;
use crate::package::boot_idx;
use crate::package::dsp;
use crate::package::handlers::{services, ServiceTable};
use crate::package::records;
use crate::package::refusal_detail::RefusalDetail;
use crate::package::resident::platform::TablePlatform;
use crate::package::resident::state::st;
use core::cell::Cell;
use core::ptr::addr_of_mut;
use discover::Found;
use dkheader::PackageHeader;
use dkrt_abi::dev_addr::DevAddr;
use dkrt_abi::link::Owner;
use dkrt_abi::mem::cstr_eq;
use dkrt_abi::mem::cstr_len;
use dkrt_abi::mem::rd32;
use dkrt_abi::mem::wr32;
use dkrt_abi::module::Ctx;
use dkrt_abi::module::{Module, LOG_NAME, PROVIDER_IDX};
use dkrt_abi::package::PackageId;
use dkrt_abi::package_platform::PackagePlatform;
use dkrt_abi::plan::Verdict;
use dkrt_abi::record_mask::RecordMask;
use dkrt_abi::version::version_satisfies;
use dkrt_abi::{PROVIDER_BASE, REC_CEIL};
use dkrt_sdk::*;
use exports::Exports;
use install::{Backend, CfItems, DspInstaller, Installer, Refusal, PATCHES_MAX, SITES_MAX};
use role::{PlaceArgs, RoleSteps};

/// The most bytes of a header table the loader keeps for the planning of a boot (a module with eight machines, three effects and nine needs has about 260; a larger table is not
/// planned and the load decides). A provider file's table without its FW, FWNAMES and SITES entries holds its hooks and exports too: `machines.dks` with its builder exports needs
/// about 480.
pub(crate) const TABLE_MAX: usize = dkheader::table::BOOT_TABLE_MAX;

/// `init`, `fini`, `menu` and `tick` are image offsets in the header (NONE for a missing one): the fields of the module's `dk_module` constant
/// (`dk_module_def`), called with a `dk_module_ctx *` (`entry.rs`).
const NONE: u32 = dkheader::NONE;

// header field offsets (big endian): `[format]` of sdk/sdk.toml; the parse in `image.rs` reads the rest
const H_VERSION: usize = dkheader::H_VERSION as usize;
const H_NAME: usize = dkheader::H_NAME as usize;
/// The name part of the module id in `head` (the NAME_LEN bytes of the header's name): after the last `/`, cut to `LOG_NAME`, NUL padded.
fn name_part(head: &[u8]) -> [u8; LOG_NAME] {
    let n = head.iter().position(|b| *b == 0).unwrap_or(head.len());
    let id = &head[..n];
    let from = id.iter().rposition(|b| *b == b'/').map_or(0, |i| i + 1);
    let mut out = [0u8; LOG_NAME];
    let name = &id[from..];
    let m = name.len().min(LOG_NAME);
    out[..m].copy_from_slice(&name[..m]);
    out
}
/// FNV-1a 32 of the whole leaf of the module id in `head` (the NAME_LEN bytes of the header's name): after the last `/`, not cut.
fn name_hash(head: &[u8]) -> u32 {
    let n = head.iter().position(|b| *b == 0).unwrap_or(head.len());
    let id = &head[..n];
    let from = id.iter().rposition(|b| *b == b'/').map_or(0, |i| i + 1);
    dkheader::name_hash_bytes(&id[from..])
}
const H_REG_OFF: usize = dkheader::H_REG_OFF as usize;
const H_REG_SIZE: usize = dkheader::H_REG_SIZE as usize;
const H_DSP_OFF: usize = dkheader::H_DSP_OFF as usize;
const H_DSP_SIZE: usize = dkheader::H_DSP_SIZE as usize;

pub(crate) mod card_listing;
pub(crate) mod cards;
mod cf_code;
mod check;
mod commit;
pub(crate) mod discover;
mod display_name;
mod enroll;
pub(crate) mod exports;
mod header_tables;
pub(crate) mod install;
mod lent_table;
mod live;
mod load;
mod load_scratch;
mod menu_row_admit;
mod op_clock;
pub(crate) mod package;
mod park;
mod processor;
pub(crate) use processor::ProcessorEvent;
mod payload_walk;
mod payloads;
pub(crate) use package::PhaseKind;
pub(crate) use payload_walk::PayloadWalk;
mod images;
mod plan;
mod platform;
mod port;
mod provider_reload;
mod quiesce;
mod registry;
pub(crate) mod relay;
mod release;
pub(crate) mod role;
mod row_record;
mod settle_block;
mod tail_build;
#[cfg(test)]
pub(crate) mod tests;
mod unload;
use check::{Checked, Placed};
pub(crate) use display_name::{display_name, module_title};
use dkrt_abi::image::{self, in_file};
pub(crate) use header_tables::HeaderTables;
pub use images::{Block, Images, RealImages, Staged};
pub(crate) use images::{DeviceImages, DEVICE_IMAGES};
pub(crate) use live::live_indices;
pub use live::{live_check_load, reload_check, retire_index, take_refusal};
use load_scratch::LoadScratch;
#[cfg(test)]
#[cfg(test)]
pub(crate) use plan::test_accept;
pub use plan::{capture, find_providers, header_items, reserve_boot_settle, reset_plan};
use plan::{parse_provs, service_import_owner, table_of_file, table_span};
#[cfg(test)]
use plan::{unmet_needs, WANT_MAX};
pub use provider_reload::provider_check;
pub use quiesce::{reload_abort, reload_quiesce};
pub use registry::{RealRegistry, Registry};
pub use row_record::keep_row;
pub(crate) use unload::retire_sdk;
use unload::{drop_registrations, retire_jobs};

/// What a provider record keeps after its load started: the copy of its header table (HOOKS, EXPORTS and SLOTS; for the port file the whole table; the staged file is gone once `init` reads
/// from the store) and the size of its image.
#[derive(Clone, Copy)]
pub(crate) struct ProvRec {
    pub block: Option<Block>,
    pub len: u32,
    pub image_size: u32,
    /// The PROVIDES identity and optional callback order, read before the staged bytes can change.
    pub provides: Option<(u32, u32)>,
    pub callback_order: Option<u32>,
    /// The provider is up (`None`: it is not) and the resident-only v1 query entry it published (zero: it has none). One field, so the row that answers commands and the entry
    /// that answers queries are made and withdrawn together (`bring_up`, `take_down`).
    live: Option<u32>,
    /// Bytes of the DSP image of the file (0: it has no DSP section): the bound of the entries of its DSP slot fills.
    pub dsp_image: u32,
    /// The patches the file declared in `init` (`dk_service_declare_patch`): name hash, value, length. Kept by the commit for the install; `npatch` of them.
    pub patches: [(u32, u32, u8); install::SERVICE_PATCHES_MAX],
    pub npatch: u8,
}

impl ProvRec {
    /// The provider is up from now on: its row answers commands, and `query_v1` (zero: none) answers queries.
    pub(crate) fn bring_up(&mut self, query_v1: u32) {
        self.live = Some(query_v1);
    }

    /// The provider answers neither a query nor a command any more.
    pub(crate) fn take_down(&mut self) {
        self.live = None;
    }

    /// The resident query entry; zero when the provider is down or has none.
    fn query_entry(&self) -> u32 {
        self.live.unwrap_or(0)
    }

    /// Where the service stands in the callback order: the key its row in the service table and its rows at the relay sites are sorted by (`provider_rows::sort_key`).
    pub(crate) fn sort_key(&self) -> crate::package::provider_rows::SortKey {
        crate::package::provider_rows::sort_key(
            self.callback_order,
            self.provides.map_or(0, |p| p.0),
        )
    }

    pub const EMPTY: ProvRec = ProvRec {
        block: None,
        len: 0,
        image_size: 0,
        provides: None,
        callback_order: None,
        live: None,
        dsp_image: 0,
        patches: [(0, 0, 0); install::SERVICE_PATCHES_MAX],
        npatch: 0,
    };
}

/// Which loads the loader accepts. The boot hook loads the module set; after it only a live job loads (docs/plans/extension-model.md E5c).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    /// The state after reset and after the boot's loop: `load` is `E_BOOT_ONLY`.
    Closed = 0,
    /// While the boot hook loads the selection: the CF part of a module with DSP code is published at once (the machine view is built soon after the
    /// hook, and the frames that carry DSP code do not flow yet); the DSP part follows over the UI-loop passes.
    Boot = 1,
    /// While a live job loads a module file: a reload loads the new file into the record of the old module (`Loader::reload_load`), a load takes the first free record
    /// (`Loader::live_load`). Nothing else loads in this phase.
    Live = 2,
}

/// Where a load puts the file: the first free module record, a module's own record (a reload loads into the record of the module it replaces, so the
/// owner ids in the machine and DSP rows do not move), or a provider record (a service file).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Slot {
    Free,
    Module(usize),
    Provider(usize),
}

impl Slot {
    /// The fixed record, if the slot names one.
    fn fixed(self) -> Option<usize> {
        match self {
            Slot::Free => None,
            Slot::Module(r) | Slot::Provider(r) => Some(r),
        }
    }
}

/// The module lifecycle: stage, check, place, init, commit (and DSP) with an undo for each step, and the boot's planning tables. One zero-initialised static
/// (`LOADER`); its methods take `&mut self`.
///
/// What module code can reach while `init` or `fini` runs is not in here: the module records (`DKRT_INDEX` and the entries it holds: the module, its path, menu and runtime
/// version), `DKRT_CTXS`, `DKRT_TICKS`, `BOOT_IDX`, `CALLED_NEED`, `collect::ACTIVE`, `DKRT_BOOT` and the service rows. The loader is their
/// only writer.
pub struct Loader<P: PackagePlatform, M: Images, R: Registry> {
    p: P,
    m: M,
    r: R,
    phase: Phase,
    /// The provider record whose file a reload check or prepare is reading (`provider_check`): the stock-bytes check of the new file does not count the sites that record holds.
    replacing: Option<u8>,
    /// The role word of each record's file (0 module, 1 service, 2 port): which `RoleSteps` its undo uses.
    roles: [u8; records::REC_MAX],
    /// The name of the missing module of the last load that failed with E_IMPORT (`import_needs`), NUL padded; empty when none. The boot clears it before
    /// each load and takes it after.
    missing: [u8; NEEDS_LEN],
    /// The first item that `init`'s declarations and the header table do not both hold, of the last load that failed with E_DECL_KIND: (tag of the item, its first
    /// word), and 0x100 added to the tag when only the header has it. `(0, 0)`: none (`report_provider` logs it).
    decl_diff: (u32, u32),
    /// The name hash that the port file did not list, of the last service file that failed with E_IMPORT for it (`port::Lookup::Unlisted`); 0: none.
    import_hash: u32,
    /// The name hash of the import that the last `check_file` could not resolve (0: none). A live check relaxes the refusal only when a found provider that is not up yet exports that name.
    import_name: u32,
    /// The header table of the module at each selection index, kept while the boot reads each file once (`capture`), and whether the plan accepted it.
    tables: HeaderTables,
    /// The DSP load of the packages admitted so far: (load, largest per-voice cost), which `dkrt_capacity` reports as used and largest of
    /// `CAPK_DSP_COST`; the module set is fixed per session, so the admission is the load.
    /// The providers the boot's search found: their paths and tables. Provider `j` is record `PROVIDER_BASE + j`.
    found: Found,
    /// The name part of the module id (after the `/`, 12 bytes: the log's width, NUL padded) of the file at each selection index, kept by `capture` for a plan refusal; all zero: no header was read.
    log_name: [[u8; LOG_NAME]; BOOT_ROWS],
    /// The settle block the boot reserved before its first module block (`reserve_boot_settle`), until the boot's settle uses and frees it.
    boot_settle: Option<Block>,
    /// The same for the last file `check_file` read a header of (zero when the last check did not get that far).
    last_name: [u8; LOG_NAME],
    /// FNV-1a 32 of the whole leaf of the module id (after the last `/`, not cut to `LOG_NAME`), for `MODULE_COMMIT`.
    last_hash: u32,
    /// The providers the boot tried and refused (the admission, or the manager's bring-up): the live check does not count them. A provider that is only not up (nothing needed it, or
    /// the manager took it down when its last consumer went) is not here: a live load brings it up again.
    unusable: [bool; PROVIDER_MAX],
    /// Why the last live check refused, for the log (`RefusalDetail`); `take_refusal` reads it and clears it.
    refusal: Cell<RefusalDetail>,
    /// The table copy of each provider record (`role.rs`).
    provs: [ProvRec; PROVIDER_MAX],
    /// The functions the loaded providers offer by name; an import that the runtime's table lacks resolves here.
    exports: Exports,
    /// The hook sites and slot words of the loaded providers in the image (the ColdFire backend). Not armed in safe mode.
    installer: Installer,
    /// The slots of the providers' DSP code in core/dsp-link's slot block (the DSP backend).
    dsp_install: DspInstaller,
    /// The selection index of each module record (`u8::MAX`: none): the late teardown of a service names the dependents' states by it.
    /// Stored as the index plus 1, so that 0 (none) is the zero fill of the static: a non-zero initial value would put the whole loader in `.data` (read it with `sel_of`).
    sel_of_rec: [u8; REC_CEIL],
    /// How far a teardown of each record got (`TORN_*`): what a reload that gives up may still give back, and that a second stop does nothing.
    torn: [u8; records::REC_MAX],
    /// The operation (a boot or the live job) the lifecycle events belong to (`Rt` enters and leaves it; the installer gate reads it).
    ops: op_clock::OpClock,
    /// Host tests: the next this many restores answer busy, as when a task below the UI task is not parked (the gate itself is covered by `park_tests`).
    #[cfg(test)]
    busy_restores: u32,
    /// The tick address of a record (a module, or a service of a reload) whose tick the teardown stopped (valid while `TORN_TICK` is set): a reload that cannot finish gives it back.
    saved_tick: [u32; records::REC_MAX],
    /// The block count when a reload closed the entries of each module (`TORN_DRAIN`); `None`: the platform has no block clock.
    drain_at: [Option<u32>; records::REC_MAX],
    /// A package the package manager starts applies the records of the services in the table first and leaves those of the loaded service files to `attach`
    /// (`package_attach`): set for the duration of `package_start`.
    split_apply: bool,
    processors: [processor::Job; REC_CEIL],
    processor_work: RecordMask,
    /// The change number of the module set: it moves each time a module or a service goes live and each time a record's memory is released (an unload, a reload, a load that
    /// failed, a take-down at boot), so no module and no host command has to say that something changed. A host asks for it (RELOAD_STATE) and reads the module list again when it
    /// differs from the one it saw. 0 at each boot; wraps.
    changes: u32,
}

/// Bits of `Loader::torn`.
const TORN_TICK: u8 = 1;
/// The stop went past its last busy answer: the old code is gone and `reload_abort` cannot give it back.
const TORN_STOPPED: u8 = 2;
/// Something that cannot be undone has begun (a DSP clear, a processor retirement, the drop of the jobs): `reload_abort` gives nothing back.
const TORN_LEAVING: u8 = 4;
/// The entries of the module are closed and the wait of a reload has started (`drain_at`).
const TORN_DRAIN: u8 = 8;

/// The loader of the device.
pub(crate) type Real = Loader<TablePlatform, DeviceImages, RealRegistry>;

static mut LOADER: Real = Loader::new(TablePlatform, DEVICE_IMAGES, RealRegistry);

fn loader() -> &'static mut Real {
    unsafe { &mut *addr_of_mut!(LOADER) }
}

/// The loader of the device, for the package manager's session (`lifecycle`).
pub(crate) fn real() -> *mut Real {
    addr_of_mut!(LOADER)
}

/// Copy the query address out of the loader before entering provider code. Both run on the UI task.
pub fn resident_query(provider: u32, minimum: u32) -> Result<u32, i32> {
    loader().resident_query(provider, minimum)
}

/// Whether the provider is up at version `minimum`, before a command runs on its row (`dkrt_service_command`). Both run on the UI task.
pub fn resident_command(provider: u32, minimum: u32) -> Result<(), i32> {
    loader().resident_command(provider, minimum)
}

/// The name part of the module id of the last file whose header a check read (zero: none); a live or reload job reports it.
pub fn last_name() -> [u8; LOG_NAME] {
    loader().last_name
}

/// Validate and load the `.dkm` at `path`. See `dkrt_load`.
pub unsafe fn load(path: *const u8) -> i32 {
    loader().load(path)
}

/// The change number of the module set (`Loader::changes`). Any task; reads one word.
pub(crate) fn change_number() -> u32 {
    unsafe { core::ptr::read_volatile(core::ptr::addr_of!((*real()).changes)) }
}

/// Safe mode: the installer writes nothing.
pub unsafe fn set_safe() {
    loader().set_safe()
}

/// Give the installer the relay pool and stub of the resident core, found through its info table. Once, at the package's first-use setup (after the boot's claim of the pool).
pub(crate) unsafe fn locate() {
    loader().locate()
}

/// The module record loaded from the store path `path` (NUL terminated), and its selection index: what a live job names its module by.
pub unsafe fn rec_of_path(path: *const u8) -> Option<(usize, usize)> {
    loader().rec_of_path(path)
}

/// Does the DSP loader hold a module it could not release? Permanent until the next boot: every load and reload is refused.
pub unsafe fn dsp_retained(rec: usize) -> bool {
    dsp::keeps(rec)
}

/// How far the DSP loader has got with its loads: a counter that moves when an image or a row goes out or a load starts.
pub unsafe fn dsp_progress() -> u32 {
    let d = dsp::ds();
    d.step.wrapping_add(d.transfers).wrapping_add(d.row_writes)
}

/// Is `path` the store path of a loaded provider (a service file)?
pub unsafe fn is_provider_path(path: *const u8) -> bool {
    provider_of_path(path).is_some()
}

/// The provider record loaded from the store path `path` (NUL terminated): what a live job names a service by.
pub unsafe fn provider_of_path(path: *const u8) -> Option<usize> {
    let mut j = 0;
    while j < PROVIDER_MAX {
        let rec = PROVIDER_BASE + j;
        if records::module(rec).used != 0 && cstr_eq(records::path(rec).as_ptr(), path) {
            return Some(rec);
        }
        j += 1;
    }
    None
}

/// The name of the missing module of the last load that failed with `E_IMPORT` (`Loader::missing`).
pub(crate) fn missing() -> [u8; NEEDS_LEN] {
    loader().missing()
}

/// A host test seeds a record by hand: no teardown of an earlier test is half done.
#[cfg(test)]
pub(crate) unsafe fn test_clear_torn() {
    loader().torn = [0; records::REC_MAX];
}

impl<P: PackagePlatform, M: Images, R: Registry> Loader<P, M, R> {
    /// Safe mode: the installer writes nothing.
    pub(crate) fn set_safe(&mut self) {
        self.installer.set_armed(false)
    }

    /// The relay pool and stub of the resident core go to the installer: a relay hook's check and install both ask it. A pool that is absent is reported by the boot's claim and refuses a
    /// relay hook with `E_MISSING`; a pool the runtime cannot use is logged here, with its code.
    pub(crate) unsafe fn locate(&mut self) {
        match relay::RelayPool::locate(&self.p) {
            Ok(pool) => self.installer.locate(pool),
            Err(dkrt_sdk::E_MISSING) => {}
            Err(code) => crate::package::resident::dlog::warn(b"relay pool bad\0\0", code as u32),
        }
    }

    /// The module record loaded from the store path `path` (NUL terminated), and its selection index: what a live job names its module by.
    pub(crate) unsafe fn rec_of_path(&self, path: *const u8) -> Option<(usize, usize)> {
        let mut rec = 0;
        while rec < REC_CEIL {
            if records::module(rec).used != 0 && cstr_eq(records::path(rec).as_ptr(), path) {
                let k = self.sel_of(rec) as usize;
                return if k < BOOT_ROWS { Some((rec, k)) } else { None };
            }
            rec += 1;
        }
        None
    }

    pub const fn new(p: P, m: M, r: R) -> Self {
        Loader {
            p,
            m,
            r,
            phase: Phase::Closed,
            replacing: None,
            #[cfg(test)]
            busy_restores: 0,
            roles: [0; records::REC_MAX],
            missing: [0; NEEDS_LEN],
            decl_diff: (0, 0),
            import_hash: 0,
            import_name: 0,
            tables: HeaderTables::NEW,
            found: Found::new(),
            log_name: [[0; LOG_NAME]; BOOT_ROWS],
            boot_settle: None,
            last_name: [0; LOG_NAME],
            last_hash: 0,
            unusable: [false; PROVIDER_MAX],
            refusal: Cell::new(RefusalDetail::NONE),
            provs: [ProvRec::EMPTY; PROVIDER_MAX],
            exports: Exports::new(),
            installer: Installer::new(),
            dsp_install: DspInstaller::new(),
            sel_of_rec: [0; REC_CEIL],
            torn: [0; records::REC_MAX],
            ops: op_clock::OpClock::new(),
            saved_tick: [0; records::REC_MAX],
            drain_at: [None; records::REC_MAX],
            split_apply: false,
            processors: [processor::Job::FREE; REC_CEIL],
            processor_work: RecordMask::EMPTY,
            changes: 0,
        }
    }

    /// The name of the missing module of the last load that failed with `E_IMPORT`, NUL padded; empty when none.
    pub fn missing(&self) -> [u8; NEEDS_LEN] {
        self.missing
    }

    /// The record of the provider named `provider` that is up and has what `wants` asks of it, at version `minimum`: `E_CONTEXT` outside a closed loader, `E_MISSING` for none,
    /// `E_CONTRACT` for an incompatible version.
    fn provider_up(
        &self,
        provider: u32,
        minimum: u32,
        wants: impl Fn(&ProvRec) -> bool,
    ) -> Result<&ProvRec, i32> {
        if self.phase != Phase::Closed {
            return Err(E_CONTEXT);
        }
        for record in self.provs.iter() {
            if !wants(record) {
                continue;
            }
            if let Some((name, version)) = record.provides {
                if name == provider {
                    return if version_satisfies(version, minimum) {
                        Ok(record)
                    } else {
                        Err(E_CONTRACT)
                    };
                }
            }
        }
        Err(E_MISSING)
    }

    fn resident_query(&self, provider: u32, minimum: u32) -> Result<u32, i32> {
        // the entry is published from the activation of the package to its deactivation: a provider with one is up
        self.provider_up(provider, minimum, |r| r.query_entry() != 0)
            .map(|r| r.query_entry())
    }

    fn resident_command(&self, provider: u32, minimum: u32) -> Result<(), i32> {
        self.provider_up(provider, minimum, |r| r.live.is_some())
            .map(|_| ())
    }
}

/// The provider of the last `_open` stub that answered DK_E_MISSING since the clear before `init` (`stub_missing`), NUL padded; empty when none.
/// When `init` returns DK_E_MISSING, `Loader::missing` takes it and the load fails with E_IMPORT, as for an unresolved import.
static mut CALLED_NEED: [u8; NEEDS_LEN] = [0; NEEDS_LEN];

/// Called by the stub of an absent service's `_open`: records `provider` (`core/usb-bulk` becomes `usb-bulk`) as the need, replacing an earlier one.
pub fn stub_missing(provider: &'static str) {
    let n = match provider.rfind('/') {
        Some(at) => &provider[at + 1..],
        None => provider,
    };
    let b = n.as_bytes();
    unsafe {
        CALLED_NEED = [0; NEEDS_LEN];
        let mut k = 0;
        while k < b.len() && k < NEEDS_LEN {
            CALLED_NEED[k] = b[k];
            k += 1;
        }
    }
}
