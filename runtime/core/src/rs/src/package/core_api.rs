//! Interface C of docs/ARCHITECTURE.md, the core's side: `RealCore` (what a service calls through `CoreApi`), `FakeCore` (host tests) and the few core functions
//! a service may name directly. The trait and the pure types are in the crate `dkrt-abi`. The services reach the core through this module only
//! (`check:layers` enforces it).
//!
//! `RealCore` is a zero-sized type that delegates to the core functions, so a call through it costs what the direct call cost. A function that a host test must
//! drive takes a generic `C: CoreApi` (no `dyn`: the runtime has no allocator and no vtables); everything else calls the `REAL_CORE` constant.
use crate::package::declarations;
use crate::package::registry;
use crate::package::resident::{dlog, worker};
use crate::package::settings::settings;
use dkrt_abi::binding::TargetId;
use dkrt_abi::core_api::{ItemsTooSmall, ResourceId};
use dkrt_abi::declared::{DeclaredEffect, DeclaredMachine, DeclaredPage, DeclaredParameter};
use dkrt_abi::dsp::DspState;
use dkrt_abi::link::{LinkResult, Owner, Sequence, Slot, Stream, Ticket};
use dkrt_abi::provider::ConsumerId;
use dkrt_abi::settings_owner::Owner as SettingsOwner;
use dkrt_abi::settings_reply::SettingsReply;
use dkrt_abi::settings_scope::Scope;
use dkrt_sdk::api::{JobDoneFn, JobStepFn};
use dkrt_tables::TableCall;
use module_tables::Wanted;

pub use dkrt_abi::core_api::{CoreApi, ModuleFn, JOB_E_CANCELLED, LOG_INFO};

// The platform facts a service may read (the device profile, the interrupt mask, the sample-pool provider): the only platform names a service has.
pub(crate) use crate::package::resident::platform::PLATFORM;
use dkrt_abi::package_platform::PackagePlatform;
pub use dkrt_abi::platform::SamplePool;

/// What the services' host tests use of the core's job queue.
#[cfg(test)]
pub(crate) mod testing {
    pub(crate) use crate::test_lock::LOCK as TEST_LOCK;
    pub(crate) use crate::worker::{cancel, test_pump, test_reset};

    /// The core pointer a test passes to a part table of a service row, as `ServiceTable` does (`&REAL_CORE`).
    pub(crate) fn core_ptr() -> *const core::ffi::c_void {
        &super::REAL_CORE as *const super::RealCore as *const core::ffi::c_void
    }
}

/// The core's own functions, called through `CoreApi`.
#[derive(Clone, Copy)]
pub struct RealCore;

/// The value a function that needs no host test passes to a `CoreApi` call.
pub const REAL_CORE: RealCore = RealCore;

impl dkrt_abi::mem::FwMem for RealCore {}

impl RealCore {
    /// The table verbs on the tables of this run; `E_MISSING` before they are started (a safe boot, or an image with no table descriptors).
    fn tables(&self, f: impl FnOnce(&mut crate::package::tables::RtTables) -> i32) -> i32 {
        match crate::package::tables::get() {
            Some(t) => f(t),
            None => dkrt_sdk::E_MISSING,
        }
    }
}

impl CoreApi for RealCore {
    fn table(&self, name: u32) -> i32 {
        self.tables(|t| t.call(TableCall::Open { name }))
    }
    fn table_info(&self, handle: u32) -> Result<dkrt_abi::table_info::TableInfo, i32> {
        crate::package::tables::get()
            .ok_or(dkrt_sdk::E_MISSING)?
            .info(dkrt_tables::TableHandle::from_wire(handle))
            .map_err(|e| e.status())
    }
    fn table_add(&self, handle: u32, consumer: u8, key: u32, row: &[u8]) -> i32 {
        self.tables(|t| {
            t.call(TableCall::Add {
                handle,
                consumer,
                key,
                row,
            })
        })
    }
    fn table_add_at(&self, handle: u32, at: u32, consumer: u8, key: u32, row: &[u8]) -> i32 {
        self.tables(|t| {
            t.call(TableCall::AddAt {
                handle,
                at,
                consumer,
                key,
                row,
            })
        })
    }
    fn table_hold(&self, handle: u32, at: u32, key: u32, row: &[u8]) -> i32 {
        self.tables(|t| {
            t.call(TableCall::Hold {
                handle,
                at,
                key,
                row,
            })
        })
    }
    fn table_hold_free(&self, handle: u32, key: u32, row: &[u8]) -> i32 {
        self.tables(|t| t.call(TableCall::HoldFree { handle, key, row }))
    }
    fn table_park(&self, handle: u32, at: u32, row: &[u8]) -> i32 {
        self.tables(|t| t.call(TableCall::Park { handle, at, row }))
    }
    fn table_put(&self, handle: u32, at: u32, column: u8, bytes: &[u8]) -> i32 {
        self.tables(|t| {
            t.call(TableCall::Put {
                handle,
                at,
                column,
                bytes,
            })
        })
    }
    fn table_read(&self, handle: u32, at: u32, column: u8, out: &mut [u8]) -> i32 {
        match crate::package::tables::get() {
            Some(t) => t
                .read(dkrt_tables::TableHandle::from_wire(handle), at, column, out)
                .map_or_else(|e| e.status(), |()| dkrt_sdk::OK),
            None => dkrt_sdk::E_MISSING,
        }
    }
    fn table_release(&self, handle: u32, at: u32) -> i32 {
        self.tables(|t| t.call(TableCall::Release { handle, at }))
    }
    fn pool_claim(&self, of: ResourceId, module: ConsumerId, place: u8) -> i32 {
        crate::package::lifecycle::claim_service_pool(of.service(), of.pool(), module.get(), place)
    }
    fn pool_release(&self, of: ResourceId, module: ConsumerId, place: u8) -> i32 {
        crate::package::lifecycle::release_service_pool(
            of.service(),
            of.pool(),
            module.get(),
            place,
        )
    }
    fn table_row(&self, handle: u32, key: u32) -> i32 {
        self.tables(|t| t.call(TableCall::Row { handle, key }))
    }
    fn table_consumer(&self, handle: u32, at: u32) -> u8 {
        self.tables(|t| t.call(TableCall::Consumer { handle, at }))
            .max(0) as u8
    }
    fn boot_index(&self) -> u32 {
        crate::package::boot_idx::get()
    }
    fn live_op(&self) -> u32 {
        crate::package::reload::phase()
    }
    fn header_items(&self, at: u32, tag: u16, out: &mut [u8]) -> Result<usize, ItemsTooSmall> {
        crate::package::loader::header_items(at, tag, out)
    }
    fn legacy_state(&self) -> [u8; 32] {
        let map = unsafe { crate::package::resident::selection::legacy_state() };
        let mut b = [0u8; 32];
        let mut i = 0;
        while i < map.len() {
            b[4 * i..4 * i + 4].copy_from_slice(&map[i].to_be_bytes());
            i += 1;
        }
        b
    }
    unsafe fn legacy_state_clear(&self) -> i32 {
        crate::package::resident::selection::legacy_state_clear()
    }
    fn device_id(&self) -> u32 {
        PLATFORM.device_id()
    }
    unsafe fn module_name(&self, owner: u8) -> *const u8 {
        crate::package::records::module(owner as usize - 1)
            .name
            .as_ptr()
    }
    fn module_title(
        &self,
        owner: u8,
        out: &mut [u8; dkrt_abi::core_api::MODULE_TITLE_BYTES],
    ) -> bool {
        // SAFETY: the loader's state is read in the UI task, as the directory's is.
        let Some(name) = (unsafe { crate::package::loader::module_title(owner) }) else {
            return false;
        };
        *out = [0; dkrt_abi::core_api::MODULE_TITLE_BYTES];
        out[..name.text().len()].copy_from_slice(name.text().as_bytes());
        true
    }
    unsafe fn module_of(&self, ctx: *const u8) -> u8 {
        match crate::package::entry::own_rec(ctx as *mut u8) {
            Some(rec) => (rec + 1) as u8,
            None => 0,
        }
    }
    unsafe fn storage_stat(&self, root: u32, path: &[u8]) -> Result<dkrt_abi::storage::Stat, i32> {
        PLATFORM.stat(root, path)
    }
    unsafe fn storage_stat_head(
        &self,
        root: u32,
        path: &[u8],
        head: &mut [u8; 64],
    ) -> Result<(dkrt_abi::storage::Stat, usize), i32> {
        PLATFORM.stat_head(root, path, head)
    }
    fn irq_mask(&self) -> u32 {
        PLATFORM.irq_mask()
    }
    fn irq_restore(&self, sr: u32) {
        PLATFORM.irq_restore(sr)
    }
    unsafe fn settings_get(
        &self,
        owner: &SettingsOwner,
        key: &[u8],
        out: &mut [u8],
    ) -> SettingsReply {
        SettingsReply::of(settings().get(*owner, key, out))
    }
    unsafe fn settings_get_from(
        &self,
        scope: Scope,
        owner: &SettingsOwner,
        key: &[u8],
        out: &mut [u8],
    ) -> SettingsReply {
        SettingsReply::of(settings().get_from(scope, *owner, key, out))
    }
    unsafe fn settings_put(
        &self,
        scope: Scope,
        owner: &SettingsOwner,
        key: &[u8],
        value: &[u8],
    ) -> SettingsReply {
        SettingsReply::of(settings().put(scope, *owner, key, value).map(|()| 0))
    }
    unsafe fn settings_overlay_set(&self, overlay: *const dkrt_abi::service::SettingsOverlay) {
        crate::package::settings_overlay::set(overlay)
    }
    unsafe fn reload_when_possible(&self, id: &[u8]) {
        crate::package::settings_reload::reload_when_possible(id)
    }
    unsafe fn module_changes_pending(&self) -> bool {
        crate::package::settings_reload::module_changes_pending()
    }
    unsafe fn settings_changed(&self, id: &[u8]) {
        // the list of the user's bindings is no module: the bindings read it again
        if SettingsOwner::filed(id) == Some(SettingsOwner::BINDINGS) {
            crate::package::bindings::project_changed()
        } else {
            crate::package::settings_reload::changed(id)
        }
    }
    unsafe fn live(&self, op: u32, path: *const u8) -> i32 {
        crate::package::reload::dkrt_live(op, path)
    }
    unsafe fn live_state(&self) -> dkrt_sdk::DkrtLive {
        let mut out = core::mem::MaybeUninit::<dkrt_sdk::DkrtLive>::uninit();
        crate::package::reload::dkrt_live_state(out.as_mut_ptr());
        out.assume_init()
    }
    unsafe fn selection_add(&self, path: &[u8]) -> i32 {
        crate::package::resident::selection::selection_add(path)
    }
    unsafe fn module_path(&self, owner: u8) -> *const u8 {
        crate::package::scan::module_path(owner)
    }
    unsafe fn store_find(&self, dir: &[u8], name: &[u8], out: &mut [u8; 64]) -> i32 {
        crate::package::scan::store_find(dir, name, out)
    }
    unsafe fn log(&self, kind: u16, flags: u16, args: [u32; 5]) {
        dlog::ev(kind, flags, args)
    }
    fn current_source(&self) -> u8 {
        dlog::current_source()
    }
    fn load_generation(&self, owner: u8) -> u16 {
        unsafe { crate::package::records::load_generation(owner) }
    }
    unsafe fn call_module(
        &self,
        owner: u8,
        generation: u16,
        f: ModuleFn,
        arg: *mut u8,
        index: u32,
    ) -> i32 {
        if !crate::package::records::is_loaded(owner)
            || crate::package::records::load_generation(owner) != generation
        {
            return dkrt_sdk::E_NOT_FOUND;
        }
        dlog::call_module(usize::from(owner) - 1, f, arg, index);
        dkrt_sdk::OK
    }
    unsafe fn call_module_args(
        &self,
        owner: u8,
        generation: u16,
        f: *const (),
        args: &[*const u8],
    ) -> i32 {
        args_call::call(self, owner, generation, f, args)
    }
    unsafe fn job_post(
        &self,
        owner: u8,
        step: Option<JobStepFn>,
        done: Option<JobDoneFn>,
        ctx: *mut u8,
    ) -> i32 {
        worker::post(owner, step, done, ctx)
    }
    unsafe fn job_cancel(&self, owner: u8, id: u32) -> i32 {
        worker::cancel(owner, id)
    }
    fn bindings_revision(&self) -> u32 {
        crate::package::bindings::revision()
    }
    fn bindings(
        &self,
        kind: u8,
        from: u32,
        out: &mut [dkrt_abi::binding::BindingRow],
    ) -> Result<usize, i32> {
        crate::package::bindings::rows(kind, from, out)
    }
    fn actions(&self, from: u32, out: &mut [dkrt_abi::binding::ActionRow]) -> Result<usize, i32> {
        crate::package::bindings::actions(from, out)
    }
    fn action(
        &self,
        target: dkrt_abi::binding::TargetId,
        out: &mut dkrt_abi::binding::ActionInfo,
    ) -> i32 {
        crate::package::bindings::action(target, out)
    }
    fn fire(&self, target: dkrt_abi::binding::TargetId, index: u32, down: bool) -> i32 {
        crate::package::bindings::fire(target, index, down)
    }
    fn declared_machine(&self, owner: u8, index: u32, out: &mut DeclaredMachine) -> i32 {
        declarations::entry(owner, index, Wanted::Machine(out))
    }
    fn declared_effect(&self, owner: u8, index: u32, out: &mut DeclaredEffect) -> i32 {
        declarations::entry(owner, index, Wanted::Effect(out))
    }
    fn declared_parameter(&self, owner: u8, index: u32, out: &mut DeclaredParameter) -> i32 {
        declarations::entry(owner, index, Wanted::Parameter(out))
    }
    fn declared_page(&self, owner: u8, index: u32, out: &mut DeclaredPage) -> i32 {
        declarations::entry(owner, index, Wanted::Page(out))
    }
    fn parameter_code(&self, target: TargetId, track: u32) -> i32 {
        crate::package::parameters::code_of(target, track)
    }
    fn track_type(&self, track: u32) -> i32 {
        // the firmware read of the resident core, through its row: the package links no firmware
        let read = crate::package::resident::imports::rows().dk_debug_track_type;
        #[cfg(target_arch = "m68k")]
        if !read.is_null() {
            use dkrt_abi::dev_addr::DevAddr;
            // SAFETY: a row of the table that is not null is the resident core's function of that signature, a plain read
            unsafe {
                let read: dkrt_sdk::api::DkDebugTrackTypeFn =
                    dkrt_abi::dev_fn!(DevAddr::of_abi_addr(read).get());
                return read(track);
            }
        }
        // a host build has no firmware
        let _ = (read, track);
        -1
    }
    fn dsp(&self) -> &'static mut DspState {
        crate::package::dsp::ds()
    }
    unsafe fn info(&self, name_hash: u32) -> *const u32 {
        PLATFORM.info(name_hash)
    }
    fn link_set(&self, slot: Slot, value: u32) {
        crate::package::link::lk().set(slot, value)
    }
    fn link_set_run(&self, slot: Slot, words: &[u32]) {
        crate::package::link::lk().set_run(slot, words)
    }
    fn link_confirmed(&self, slot: Slot) -> Option<u32> {
        crate::package::link::lk().confirmed(slot)
    }
    fn link_errors(&self) -> u32 {
        crate::package::link::lk().errors()
    }
    fn link_forget(&self, win: u32, first: u32, count: u32) {
        crate::package::link::lk().forget(win, first, count)
    }
    unsafe fn link_submit(&self, owner: Owner, stream: &Stream) -> Option<Ticket> {
        crate::package::link::lk().submit(owner, stream)
    }
    fn link_result(&self, t: Ticket) -> LinkResult {
        crate::package::link::lk().result(t)
    }
    unsafe fn link_drain(&self, owner: Owner) -> bool {
        crate::package::link::lk().drain(owner)
    }
    unsafe fn link_run(&self, owner: Owner, seq: &Sequence) -> bool {
        crate::package::link::lk().run(owner, seq)
    }
}

#[cfg(test)]
pub use crate::fake_platform::FakePlatform;
#[cfg(test)]
pub use dkrt_test_support::{FakeCore, ServiceCall};

/// The shared lock of the tests that drive the runtime statics, for tests inside services.
#[cfg(test)]
pub(crate) use crate::test_lock::LOCK as TEST_LOCK;

mod args_call;
#[cfg(test)]
mod tests;
