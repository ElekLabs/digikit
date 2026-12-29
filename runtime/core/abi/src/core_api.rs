//! Interface C of docs/ARCHITECTURE.md: what a service (`src/services/*` of the runtime crate) calls in the core. A service reaches parameter rows, the
//! registry's and the DSP loader's state, the module table, settings, the store, the log, the job queue and the DSP link only through `CoreApi`, or through the
//! pure types of this crate.
//!
//! `RealCore` (runtime crate) is a zero-sized type that delegates to the core functions, so a call through it costs what the direct call cost. A function
//! that a host test must drive takes a generic `C: CoreApi` (no `dyn`: the runtime has no allocator and no vtables); everything else calls the `REAL_CORE`
//! constant. `FakeCore` (host tests of the runtime crate) records the calls in order.
//!
//! The DSP link belongs to the core (`link.rs` of the runtime crate): a service sets live values with `link_set` and sends owned streams with
//! `link_submit` (types in `crate::link`). It never asks whether the link is busy.
//!
//! Platform facts: a service reads the few it needs through `CoreApi` (`device_id`, `storage_stat`, `storage_stat_head`, `irq_mask`, `info`). The device profile comes with the device id.
use crate::binding::TargetId;
use crate::declared::{DeclaredEffect, DeclaredMachine, DeclaredPage, DeclaredParameter};
use crate::dsp::DspState;
use crate::link::{LinkResult, Owner as LinkOwner, Sequence, Slot, Stream, Ticket};
use crate::provider::ConsumerId;
use crate::settings_owner::Owner;
use crate::settings_reply::SettingsReply;
use crate::settings_scope::Scope;
use crate::storage::Stat;
use dkrt_sdk::api::{JobDoneFn, JobStepFn};

/// A module's callback as a service holds it: module code that takes the argument the module gave and an index the service chooses. Only `CoreApi::call_module` runs one.
pub type ModuleFn = unsafe extern "C" fn(*mut u8, u32);

/// The bytes of a module's name (`CoreApi::module_title`).
pub const MODULE_TITLE_BYTES: usize = dkheader::DISPLAY_NAME_BYTES;

/// The `done` status of a job that was cancelled (`sdk/include/dk/platform/job.h`).
pub const JOB_E_CANCELLED: i32 = -80;

/// `CoreApi::header_items` could not copy the items of a tag: `out` is smaller than they are. An absent tag is no error (`Ok(0)`), so a caller never takes one for the other.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ItemsTooSmall;

/// What the `dkc_header_items` import answers when `out` is too small: no item count is that large.
pub const ITEMS_TOO_SMALL: u32 = u32::MAX;

/// The flags of an info-level log record.
pub const LOG_INFO: u16 = dkrt_sdk::logk::L_INFO << dkrt_sdk::logk::LEVEL_SHIFT;

/// A resource of a service as a claim names it: the name hashes of the service and of its pool. `patchkit gen` writes one for each resource of a service
/// (`gen_resources.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResourceId {
    service: u32,
    pool: u32,
}

impl ResourceId {
    pub const fn new(service: u32, pool: u32) -> ResourceId {
        ResourceId { service, pool }
    }

    pub const fn service(self) -> u32 {
        self.service
    }

    pub const fn pool(self) -> u32 {
        self.pool
    }
}

pub trait CoreApi: crate::mem::FwMem {
    // ---- the registry's rows ---------------------------------------------------------------------------------------------
    /// The selection index of the module being loaded (`u32::MAX` outside a module load): a service that planned something per selected module (`Provider::settle`) finds
    /// the module's part by it.
    fn boot_index(&self) -> u32;
    /// The 32 bytes of the selection record's reserved area that a service kept its state in before it had a settings key (all 0: none), read once to migrate them. Removed one
    /// release after the last service has migrated.
    fn legacy_state(&self) -> [u8; 32];
    /// Zero those bytes in the record on the card, once the service has its state in its own settings key; `OK` or an error (the service tries again at the next boot).
    unsafe fn legacy_state_clear(&self) -> i32;
    /// The items of tag `tag` in the header table of the module at selection index `at`, copied into `out`: the table's own bytes, whole items, in file order. The count of
    /// items: 0 for an index the plan refused, a module without a table and an absent tag; `Err(ItemsTooSmall)` when `out` is too small for them all (nothing is written then). The
    /// core copies bytes and parses nothing of them: what a tag means, and the layout of its items, belong to `dkheader` and to the service that reads the tag (`keys::keys_of`
    /// reads `KEYS`). An `out` of `dkheader::table::BOOT_TABLE_MAX` bytes holds the items of any tag.
    fn header_items(&self, at: u32, tag: u16, out: &mut [u8]) -> Result<usize, ItemsTooSmall>;

    /// The module that a live operation changes (`reload::phase`): its owner (module record index + 1), or 0 when none runs. Today the only operation is a reload (E5); E5c
    /// (enable and disable from the menu) will extend the value to say which operation runs. From the checks of the new file until the job ends. A service
    /// leaves that module's own rows out of "used by another module" in its checks of the new file (voice types, rows), parks what the module held in the teardown instead of
    /// freeing it, and at the end of the job (`Provider::reload_done`) gives back what the new version did not take over.
    fn live_op(&self) -> u32;

    // ---- the device ------------------------------------------------------------------------------------------------------
    /// The device id of the profile the runtime was built for (`Platform::device_id`), to compare with what an adapter table records.
    fn device_id(&self) -> u32;

    // ---- the module table ------------------------------------------------------------------------------------------------
    /// The NUL-terminated id of module record `owner - 1` (`owner` is 1 or more).
    unsafe fn module_name(&self, owner: u8) -> *const u8;
    /// The name a person reads of the module in record `owner - 1` (the `NAME` entry of its file), NUL padded into `out`: `false` (`out` untouched) for a file without one.
    fn module_title(&self, owner: u8, out: &mut [u8; MODULE_TITLE_BYTES]) -> bool;
    /// The record of the module whose context is `ctx`, as record index + 1, when that module is the code running now (a call with another module's context, or
    /// from no module, gives 0). The services use it for the handle a module opens.
    unsafe fn module_of(&self, ctx: *const u8) -> u8;

    // ---- the files and the interrupt mask ---------------------------------------------------------------------------------------
    /// `Storage::stat` of the platform (`ROOT_SAMPLES` or `ROOT_STORE`, root-relative path): the services name no platform.
    unsafe fn storage_stat(&self, root: u32, path: &[u8]) -> Result<Stat, i32>;
    /// `Storage::stat_head`: the `Stat` and the first 64 bytes (the count is 0 for the root and 64 for a file).
    unsafe fn storage_stat_head(
        &self,
        root: u32,
        path: &[u8],
        head: &mut [u8; 64],
    ) -> Result<(Stat, usize), i32>;
    /// Mask interrupts; the old status register to give back to `irq_restore`.
    fn irq_mask(&self) -> u32;
    fn irq_restore(&self, sr: u32);

    // ---- settings --------------------------------------------------------------------------------------------------------
    // The calls of `Settings` in the system package (`package/settings.rs`): each names the owner, and each write its scope.
    /// The value that applies: the project's (a module or a reserved owner), else the device's. The reply holds the length, or why there is none. No service calls it yet: its first user is the
    /// switch of the FX routes to project scope (docs/plans/extensible-architecture.md, PR 2b).
    ///
    /// # Safety
    /// UI task only.
    unsafe fn settings_get(&self, owner: &Owner, key: &[u8], out: &mut [u8]) -> SettingsReply;
    /// The value of one scope.
    ///
    /// # Safety
    /// UI task only.
    unsafe fn settings_get_from(
        &self,
        scope: Scope,
        owner: &Owner,
        key: &[u8],
        out: &mut [u8],
    ) -> SettingsReply;
    /// Save `value` in one scope. A project write with no project is refused (`Refusal::NoProject`): it does not fall back to the device.
    ///
    /// # Safety
    /// UI task only.
    unsafe fn settings_put(
        &self,
        scope: Scope,
        owner: &Owner,
        key: &[u8],
        value: &[u8],
    ) -> SettingsReply;

    // ---- the settings overlay and the live job ----------------------------------------------------------------------------------
    /// A service gives the runtime the table its settings calls forward to (`SettingsOverlay`; valid while the service's file is loaded: the runtime drops it with the record).
    /// Called from the service's `init`; the owner is the source that runs then. One provider at a time.
    unsafe fn settings_overlay_set(&self, overlay: *const crate::service::SettingsOverlay);
    /// The effective settings of module `id` changed behind the module's back (the overlay's values differ from what the module read): the runtime reloads the module when it
    /// opened its settings (`settings_reload`).
    unsafe fn settings_changed(&self, id: &[u8]);
    /// Reload the loaded module `id` when possible, whether or not it opened its settings: the runtime waits for the transport to stop and retries as it does for `settings_changed`
    /// (`settings_reload`). Nothing for a module that is not loaded. UI task only.
    unsafe fn reload_when_possible(&self, id: &[u8]);
    /// Is any module change waiting or running: a reload that `settings_changed` or `reload_when_possible` asked for and that has not happened, or a live job? A service that
    /// would load a module waits while it is, so that the changes of the modules that are loaded go first. UI task only.
    ///
    /// # Safety
    /// UI task only.
    unsafe fn module_changes_pending(&self) -> bool;
    /// Queue a live job (`LIVE_LOAD`, `LIVE_UNLOAD` or `LIVE_RELOAD` of the file at `path`, NUL terminated): `dkrt_live`, with its refusals. UI task only.
    unsafe fn live(&self, op: u32, path: *const u8) -> i32;
    /// The live job's state (`dkrt_live_state`). UI task only.
    unsafe fn live_state(&self) -> dkrt_sdk::DkrtLive;
    /// Add the store file at `path` to the saved selection (what the next boot loads), as the DIGIKIT menu saves it for a module it loads live: `OK` also when the path is
    /// there already, `E_SEL_COUNT` when the selection is full, `E_SEL_PATH` for a path that is no selection entry, `E_READ` when the record cannot be read. UI task only.
    unsafe fn selection_add(&self, path: &[u8]) -> i32;

    // ---- the loaded modules and the store's module files ------------------------------------------------------------------------
    /// The NUL-terminated store path (at most 63 bytes) that the content module in record `owner - 1` was loaded from (`owner` as for `module_name`); null for a record that
    /// holds no loaded module, and for an `owner` past the module records.
    unsafe fn module_path(&self, owner: u8) -> *const u8;
    /// The store path of the file called `name` under the folder `dir` (`modules/`, any depth below it): its length and the path NUL padded in `out`, or `E_NOT_FOUND`
    /// (also without a store). The store's module listing, so the first match in path order.
    unsafe fn store_find(&self, dir: &[u8], name: &[u8], out: &mut [u8; 64]) -> i32;

    // ---- log and source --------------------------------------------------------------------------------------------------
    unsafe fn log(&self, kind: u16, flags: u16, args: [u32; 5]);
    /// The module whose code runs now (record index + 1; 0 outside module code).
    fn current_source(&self) -> u8;
    /// The load generation of the file in record `owner - 1`: it changes each time a file is loaded into that record (a `u16` that wraps; 0 for no record). A holder of a module's
    /// callback keeps the generation it saw and gives it back to `call_module`.
    fn load_generation(&self, owner: u8) -> u16;
    /// Run the module callback `f(arg, index)` of the module in record `owner - 1` with that module as the running source (what its logs, its builder calls and a fault name). A service
    /// runs module code by this and [`CoreApi::call_module_args`] only: the service decides when and which callback, the core enters the module. `OK`, or `E_NOT_FOUND` when `owner` is no loaded module or holds a
    /// file of another `generation` than the callback's (nothing runs; the module that gave the callback is gone). Task context only, never from an interrupt hook.
    ///
    /// # Safety
    /// `f` is code of the module `owner` that was loaded at `generation`.
    unsafe fn call_module(
        &self,
        owner: u8,
        generation: u16,
        f: ModuleFn,
        arg: *mut u8,
        index: u32,
    ) -> i32;
    /// [`CoreApi::call_module`] for a callback that takes two or three words, such as a page's `draw(canvas, state)` or `draw(arg, canvas, state)`: `f(args[0], args[1])` or
    /// `f(args[0], args[1], args[2])`. The same checks and the same running source; `E_RANGE` (nothing runs) for another count of words.
    ///
    /// # Safety
    /// `f` is code of the module `owner` that was loaded at `generation`, and it takes exactly `args.len()` words.
    unsafe fn call_module_args(
        &self,
        owner: u8,
        generation: u16,
        f: *const (),
        args: &[*const u8],
    ) -> i32;

    // ---- jobs ------------------------------------------------------------------------------------------------------------
    unsafe fn job_post(
        &self,
        owner: u8,
        step: Option<JobStepFn>,
        done: Option<JobDoneFn>,
        ctx: *mut u8,
    ) -> i32;
    unsafe fn job_cancel(&self, owner: u8, id: u32) -> i32;

    // ---- the DSP loader's state and tables -------------------------------------------------------------------------------
    /// The DSP loader's state (the module ranges and the load in flight); the voice and effect rows are the services' own.
    fn dsp(&self) -> &'static mut DspState;
    /// The words of the entry `name_hash` of the image's one table `dkrt_info_table` (`dkheader::name_hash` of the name that an adapter's `[[info]]` gives): the data
    /// table of an image adapter, such as `rows_info`. Null when the image has no such entry or the core does not serve it. The caller checks the words (magic, device).
    /// The core forwards to `Platform::info`; it names no service and no table.
    unsafe fn info(&self, name_hash: u32) -> *const u32;

    // ---- the platform tables (docs/plans/extensibility.md, section 3.2) -------------------------------------------------------
    // A service reaches the rows of a firmware table only through a handle. The core writes the row (masked, published last), records who wrote it and who leases it, and
    // vacates it when the service or the consumer stops. Row numbers are the firmware's (`TableInfo::first` plus the place), keys are the service's own. A verb answers a
    // negative load status when it refuses (`E_MISSING` no such table, `E_TABLE_FULL`, `E_EXISTS`, `E_BUSY`, `E_PTR_RANGE`, `E_CONTEXT`, `E_RANGE`, `E_NOT_FOUND`).
    /// A handle on the table `name` (`dkheader::name_hash` of its name) for the provider that is starting: only inside `start_in`. The handle is not negative.
    fn table(&self, name: u32) -> i32;
    /// The capacity, first number, columns and use of the table of `handle`.
    fn table_info(&self, handle: u32) -> Result<crate::table_info::TableInfo, i32>;
    /// Lease the first free row to `consumer` (a module record + 1) under `key`, filled from `row` (the columns one after the other). The row number.
    fn table_add(&self, handle: u32, consumer: u8, key: u32, row: &[u8]) -> i32;
    /// Lease row `at` to `consumer`: it is free, or held by the caller (taken over with no vacant state between).
    fn table_add_at(&self, handle: u32, at: u32, consumer: u8, key: u32, row: &[u8]) -> i32;
    /// Make the free row `at` a service-owned row with no consumer (a placeholder for a saved number).
    fn table_hold(&self, handle: u32, at: u32, key: u32, row: &[u8]) -> i32;
    /// Make the first free row a service-owned row with no consumer (a subscriber). The row number.
    fn table_hold_free(&self, handle: u32, key: u32, row: &[u8]) -> i32;
    /// A leased row becomes a held row filled from `row`, at once.
    fn table_park(&self, handle: u32, at: u32, row: &[u8]) -> i32;
    /// Rewrite one column of a leased or held row.
    fn table_put(&self, handle: u32, at: u32, column: u8, bytes: &[u8]) -> i32;
    /// Vacate one row.
    fn table_release(&self, handle: u32, at: u32) -> i32;
    /// Claim one unit of the resource `of` for `module`: a unit that no record of the module claims because the device chooses it while it runs. `place` says which one,
    /// from 0; the same place again is nothing to do. The module holds it until [`CoreApi::pool_release`] or its take-down. 0, `E_MISSING` (the service is not up or there is no such
    /// module) or `E_PLAN_FIT`.
    fn pool_claim(&self, of: ResourceId, module: ConsumerId, place: u8) -> i32;
    /// Return what [`CoreApi::pool_claim`] took with the same arguments; nothing to do when the module holds it no more. 0 or `E_MISSING`.
    fn pool_release(&self, of: ResourceId, module: ConsumerId, place: u8) -> i32;
    /// Read the first `out.len()` bytes of column `column` of row `at` into `out` (at most the column's stride): the bytes the firmware reads there now, a free row's vacant value
    /// too. The table is the one owner of the bytes of its rows, so a service that needs a row back asks here. 0 or a negative status.
    fn table_read(&self, handle: u32, at: u32, column: u8, out: &mut [u8]) -> i32;
    /// The row number of `key`, or `E_NOT_FOUND`.
    fn table_row(&self, handle: u32, key: u32) -> i32;
    /// The consumer of row `at` (module record + 1; 0: free, held or not in the table). One byte: callable from any task.
    fn table_consumer(&self, handle: u32, at: u32) -> u8;

    // ---- the directory and the binding list of the system package (docs/plans/extensible-architecture.md 4.4) ---------------------------
    // What the loaded modules offer and what controls it by default, read by an input service. The core holds the published values and never calls a service: a service asks, keeps what it
    // derives under the revision and asks again when the revision has moved. Nothing here hands out a pointer into a module.
    // All five are UI task only: the directory belongs to that task and masks no interrupt. A call from another task is refused (`E_CONTEXT`; the revision reads 0) and nothing runs.
    /// A number that moves whenever a module's actions and bindings were published or withdrawn: a counter read, no work.
    fn bindings_revision(&self) -> u32;
    /// Copy the bindings whose source is of `kind` (`dkrt_sdk::shortcuts::binding_source`) into `out`, starting at the `from`th of that kind, in module load order, each with the layer that
    /// decided it (`BindingRow::layer`): how many were copied (fewer than `out.len()` at the end). `Err` is a status for a list that cannot be read; the module defaults alone never fail.
    fn bindings(
        &self,
        kind: u8,
        from: u32,
        out: &mut [crate::binding::BindingRow],
    ) -> Result<usize, crate::provider::Status>;
    /// Copy the actions of the loaded modules into `out`, starting at the `from`th, in module load order and in the order each module declares them: how many were copied (fewer than
    /// `out.len()` at the end). Every action is listed, whether or not a binding names it.
    fn actions(
        &self,
        from: u32,
        out: &mut [crate::binding::ActionRow],
    ) -> Result<usize, crate::provider::Status>;
    /// What the loaded module of `target` declares of its action: the page it is for and its label. `OK`, or `E_NOT_FOUND` for a module that is not loaded or an action it does not declare.
    fn action(&self, target: crate::binding::TargetId, out: &mut crate::binding::ActionInfo)
        -> i32;
    /// Run the action of `target` as its module: its `on` when `down`, else its `off`, with `index`. `OK`, also when it has nothing to run for that edge; `E_NOT_FOUND` (nothing runs) when
    /// the module is gone, no longer declares it or was loaded anew. UI task only.
    fn fire(&self, target: crate::binding::TargetId, index: u32, down: bool) -> i32;

    // ---- what a module declares with tables (`crate::declared`) --------------------------------------------------------
    /// Copy entry `index` of the machine table of the module in record `owner - 1` into `out`. `OK`; `E_NOT_FOUND` (`out` not to be used) for a module that is gone or declares no
    /// such entry, or an entry it has damaged since its load; `E_CONTEXT` from another task than the UI task. The entries are there from before the module's `init` to its end.
    fn declared_machine(&self, owner: u8, index: u32, out: &mut DeclaredMachine) -> i32;
    /// `declared_machine` for the effect table.
    fn declared_effect(&self, owner: u8, index: u32, out: &mut DeclaredEffect) -> i32;
    /// `declared_machine` for the parameter table.
    fn declared_parameter(&self, owner: u8, index: u32, out: &mut DeclaredParameter) -> i32;
    /// `declared_machine` for the table of custom pages.
    fn declared_page(&self, owner: u8, index: u32, out: &mut DeclaredPage) -> i32;

    // ---- the sound -------------------------------------------------------------------------------------------------------
    /// The machine type of `track` of the active kit, from the firmware's own accessors (read only); -1 for none: no project, or no such track.
    fn track_type(&self, track: u32) -> i32;

    // ---- parameters ------------------------------------------------------------------------------------------------------
    /// The firmware's code of the declared parameter `target` on `track`, from the service that owns it (`ParameterStore::row_code`); else a negative status
    /// (`E_NOT_FOUND`: no loaded module has it, or `track` has not its machine). Only for a service, in the UI task. The code holds until a module is loaded or
    /// unloaded, and for a machine's knob while `track` has that machine.
    fn parameter_code(&self, target: TargetId, track: u32) -> i32;

    // ---- the DSP link ----------------------------------------------------------------------------------------------------
    /// Set the live value of `slot`. The core sends it (the newest value only) and sends it again when a write failed.
    fn link_set(&self, slot: Slot, value: u32);
    /// Set the live values of the consecutive words from `slot` (at most `RUN_WORDS`), sent in one transfer: the DSP reads all of them old or all new.
    fn link_set_run(&self, slot: Slot, words: &[u32]);
    /// The value of `slot` that the DSP has taken (`None`: none yet, or the DSP restarted since).
    fn link_confirmed(&self, slot: Slot) -> Option<u32>;
    /// Live writes that failed so far (each is sent again).
    fn link_errors(&self) -> u32;
    /// Drop the live values of the `count` words from `first` of window `win` (their row is gone): nothing more is sent for them.
    fn link_forget(&self, win: u32, first: u32, count: u32);
    /// Queue a request of `owner`. `None` when the queue is full or the request is not valid (an empty or odd-sized transfer, a reserved window).
    unsafe fn link_submit(&self, owner: LinkOwner, stream: &Stream) -> Option<Ticket>;
    /// The result of a request, for its owner only. A terminal result is given once.
    fn link_result(&self, t: Ticket) -> LinkResult;
    /// Cancel the queued requests of `owner` and wait for its transfer in flight. `false` when that did not end in time.
    unsafe fn link_drain(&self, owner: LinkOwner) -> bool;
    /// Send `seq` for `owner` and wait for the result (error paths and unload clears). `true` when every step was taken.
    unsafe fn link_run(&self, owner: LinkOwner, seq: &Sequence) -> bool;
}
