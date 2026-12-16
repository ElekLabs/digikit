//! The owner object of the `machines` service. It holds the state that the old statics held: the collection of the builder calls (`Builder`), the click state of the machine
//! page (`Slots`), the parking passes of absent numbers (`Parking`) and what `attach` hands to the per-record `apply` (`Applied`). The registry state, the sticky numbers, the voice
//! rows and the guard's memory are tables the service keeps by name (`registry::DKRT_REG`, `assign::DKRT_ASSIGN`, `rows::DKRT_VROWS`, `guard::DKRT_GUARD`), and the image table the
//! assembler hooks read is `info::DKRT_MF_TAB`: README.md names the reader of each.
//! `Provider` (`start`, `attach`, `detach`, `settle`, `reload_done`), `Ticker` and `Describe` are here, in one block each; `records.rs` and `dsp/part.rs` hold the other parts.
use crate::apply::Applied;
use crate::build::Builder;
use crate::carry::Carry;
use crate::declared::Declared;
use crate::native_page::PageTable;
use crate::parking::Parking;
use crate::slots::Slots;
use crate::steps::Steps;
use crate::{assign, dsp, info, registry, selection_view, unload};
use core::mem::MaybeUninit;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::provider::WordSink;
use dkrt_abi::provider::{Consumer, ConsumerId, Describe, Provider, Status, Ticker};
use dkrt_abi::record_mask::RecordMask;
use dkrt_abi::service::{tick_phase, SettleCtx, TableFault};
use dkrt_sdk::limits;
use dkrt_sdk::records::KINDS_MACHINES;
use dkrt_sdk::{E_NO_REGISTRY, OK};
use dkrt_svc_bitmap::glyph::GlyphTable;
use dkrt_svc_rows::rows_info::RegState;
use dkrt_svc_rows::RowTable;

/// The platform table of the machines' parameter rows (`runtime/platform/rows/module.toml`).
const PARAM_TABLE: &str = "machine_param_rows";
/// The platform table of the machine-type rows (`runtime/platform/rows/module.toml`).
const TYPE_TABLE: &str = "machine_types";
/// The platform table of the page rows of a device that keeps its machines' knobs in page rows (`runtime/platform/rows/module.toml`); a device without it has none.
const PAGE_TABLE: &str = "page_rows";

/// The glyph table of the machine parameters: a row of each (the codes are the rows').
pub type Glyphs = GlyphTable<{ limits::PARAM_ROWS }>;

/// The machines service: nothing collected, no click queued, nothing parked. The file's cell holds the one instance (`Provider::start_in`).
pub struct Machines {
    /// The registry state only the owner reads: the parameter table, the owners of the page rows and the strings the firmware's rows point at.
    reg: RegState,
    builder: Builder,
    clicks: Slots,
    /// The glyph each parameter code draws in its cell (`dkrt-svc-bitmap::glyph`): the knob method of the Sound class reads it.
    glyphs: Glyphs,
    /// The declared range of each parameter row: the turn of a module's row steps by it (`steps`).
    steps: Steps,
    /// The block reading of the last settle tick and the part of a 100 ms period not yet used (`settle_due`).
    settle_at: Option<u32>,
    settle_clock: dkcontrols::SettleClock,
    /// The ranges the voice of each machine reads its words in (for the peer-CPU voice host).
    declared: Declared,
    parking: Parking,
    applied: Applied,
    /// The sticky map the copy before a reload handed over, until the first plan of numbers takes it.
    carry: Carry,
    /// The native pages of the registered machines (`native_page/`): the hooks of the service file read it, and its descriptors are addresses of it, so it stays where the owner
    /// is made.
    pages: PageTable,
    /// The types in the machine list `start` built (`list`).
    #[cfg(feature = "peer-audio")]
    peer_voices: crate::peer_voices::PeerVoices,
}

impl Machines {
    /// An owner with nothing collected, no action set and the gate closed; no image table is bound (`start` binds it).
    pub fn new() -> Machines {
        Machines {
            // SAFETY: all-zero bytes are the state of a registry with no row owned
            reg: unsafe { core::mem::zeroed() },
            builder: Builder::new(),
            clicks: Slots::new(),
            glyphs: Glyphs::new(),
            steps: Steps::new(),
            settle_at: None,
            settle_clock: dkcontrols::SettleClock::new(),
            declared: Declared::new(),
            parking: Parking::new(),
            applied: Applied::new(),
            carry: Carry::new(),
            pages: PageTable::new(0),
            #[cfg(feature = "peer-audio")]
            peer_voices: crate::peer_voices::PeerVoices::absent(),
        }
    }

    /// The collection of the module whose `init` is open: the builder calls of the service file reach it here.
    pub fn builder(&mut self) -> &mut Builder {
        &mut self.builder
    }

    /// The registry state (the parameter table, the owners of the page rows, the strings of the machine, parameter and page rows).
    pub fn reg(&self) -> &RegState {
        &self.reg
    }

    /// The parking passes and the registry state, for the DSP part (`dsp/part.rs`): one borrow of each field.
    pub(crate) fn parking_and_reg(&mut self) -> (&mut Parking, &mut RegState) {
        (&mut self.parking, &mut self.reg)
    }

    /// The commit of the open module's collection: the free rows it needs are read from the registry state.
    ///
    /// # Safety
    /// `c` is the loader's commit context.
    pub(crate) unsafe fn commit_builder<C: CoreApi>(
        &mut self,
        core: &C,
        module: usize,
        c: &dkrt_abi::service::ModuleCommitCtx,
    ) -> i32 {
        self.builder
            .commit(core, &self.reg, module, c, &mut self.declared)
    }

    /// `dk_machine_param_get` and `dk_machine_param_set` of the file, owner half: what the call resolves to (the owner of the parameter rows is the registry state). The firmware half runs
    /// outside the owner (`paramapi::read`, `paramapi::write`).
    ///
    /// # Safety
    /// As `Slots::param_target`.
    pub unsafe fn param_target<C: CoreApi>(
        &self,
        core: &C,
        track: u32,
        word: u32,
    ) -> Result<crate::paramapi::Target, i32> {
        self.clicks.param_target(
            core,
            &self
                .reg
                .params
                .consumers::<_, { crate::registry::MAX_PARAM }>(core),
            track,
            word,
        )
    }

    /// The owner has opened `params` (`RowTable::open` inside `start_in`): the host test of an owner made with `new`, which `start_in` did not make, gives it the table.
    #[cfg(any(test, feature = "test-support"))]
    pub fn bind_params_for_test(&mut self, params: RowTable) {
        self.reg.params = params;
    }

    /// The owner has opened `pages` (`RowTable::open` inside `start_in`): as `bind_params_for_test`, for the table of the page rows.
    #[cfg(any(test, feature = "test-support"))]
    pub fn bind_pages_for_test(&mut self, pages: RowTable) {
        self.reg.pages = pages;
    }

    /// The machine row of run-time type `k` (counted from the first) as the placeholder of an absent machine, as `park_absent` makes it: the host test of the service file has no
    /// sticky number whose module is not loaded.
    ///
    /// # Safety
    /// The image has the registry.
    #[cfg(any(test, feature = "test-support"))]
    pub unsafe fn hold_missing_for_test<C: CoreApi>(&mut self, core: &C, k: usize) {
        let inf = dkrt_svc_rows::rows_info(core);
        unload::reset_machine_row(core, &mut self.reg, inf, k, true);
    }

    /// Open the click flow as a click on a row of `owner` would (`take_click`): the host test of the service file has no loaded module to start one.
    #[cfg(any(test, feature = "test-support"))]
    pub fn open_flow_for_test(&mut self, ctx: crate::paramapi::Ctx) {
        self.clicks.begin_flow(ctx);
    }

    /// Register page 0 of the first reserved type with encoder 3 bound to parameter code `code`: the host test of the service file has no loaded module that registers one.
    #[cfg(any(test, feature = "test-support"))]
    pub fn register_page_for_test(&mut self, code: u32) {
        let mut bindings = [[0u32; 3]; crate::native_page::ENCODERS];
        bindings[0] = [1, code, 3];
        self.pages
            .register(0, 0, 1, 0, b"T", 1, 1, &bindings, &[], 0, false)
            .expect("register");
    }

    /// The glyph of each parameter code: the knob method of the Sound class reads it, `apply` writes it.
    pub fn glyphs(&mut self) -> &mut Glyphs {
        &mut self.glyphs
    }

    /// The declared range of parameter row `k`: the host test of the service file has no loaded module whose records `apply` reads.
    #[cfg(any(test, feature = "test-support"))]
    pub fn set_range_for_test(&mut self, k: usize, min: i32, max: i32) {
        self.steps.set(k, min, max, u32::MAX, 0);
    }

    /// A bound between parameter rows `lower` and `upper`, as `apply` sets it from the commit's arguments.
    #[cfg(any(test, feature = "test-support"))]
    pub fn set_bound_for_test(&mut self, lower: usize, upper: usize, gap: u32) -> bool {
        self.steps.set_bound(lower, upper, gap)
    }

    /// Whether any loaded module owns a parameter row: the turn of the machine page asks the firmware only then.
    ///
    /// # Safety
    /// Reads the core's parameter rows.
    pub unsafe fn has_rows<C: CoreApi>(&self, core: &C) -> bool {
        self.reg
            .params
            .consumers::<_, { crate::registry::MAX_PARAM }>(core)
            .iter()
            .any(|o| *o != 0)
    }

    /// The range of the module parameter row with code `code`, or `None` when no loaded module owns that row: the turn of the machine page steps such a row itself.
    ///
    /// # Safety
    /// Reads the core's parameter rows.
    pub unsafe fn row_range<C: CoreApi>(&self, core: &C, code: u32) -> Option<(i32, i32)> {
        let k = code.wrapping_sub(crate::records::param_first(core)) as usize;
        let owners = self
            .reg
            .params
            .consumers::<_, { crate::registry::MAX_PARAM }>(core);
        if *owners.get(k)? == 0 {
            return None;
        }
        self.steps.range(k)
    }

    /// The code of the row the bound of the module parameter row with code `code` names (`dk_machine_param_set_bound`), for the caller to read its stored word; `None` for a row
    /// with no bound.
    ///
    /// # Safety
    /// Reads the core's parameter rows.
    pub unsafe fn row_partner<C: CoreApi>(&self, core: &C, code: u32) -> Option<u32> {
        let first = crate::records::param_first(core);
        let k = code.wrapping_sub(first) as usize;
        Some(first.wrapping_add(self.steps.bound(k)?.partner() as u32))
    }

    /// The raw value of the module parameter row with code `code` on `track` after a turn of `counts` (with the event's coarse byte) from `value`, stepped by the row's curve and
    /// scale, held against `partner` (the stored word of the row `row_partner` named) and clamped to its range; `None` when no loaded module owns that row.
    ///
    /// # Safety
    /// Reads the core's parameter rows.
    pub unsafe fn row_turn<C: CoreApi>(
        &mut self,
        core: &C,
        code: u32,
        track: u32,
        (counts, coarse): (i32, bool),
        (value, partner): (i32, Option<i32>),
    ) -> Option<i32> {
        self.row_range(core, code)?;
        let k = code.wrapping_sub(crate::records::param_first(core)) as usize;
        self.steps
            .turn(k, track as usize, counts, coarse, value, partner)
    }

    /// `dk_machine_param_set_turn_scale`, owner half: the calling module's `word`-th row gets `raw` words per step on `track`. The status the call answers: 0, `E_STATE` outside module
    /// code, `E_ARG` for a track above 15, a word the module does not have or a scale out of 1 ..= the row's own step; a refusal is logged.
    ///
    /// # Safety
    /// Reads the core's parameter rows.
    pub unsafe fn set_turn_scale<C: CoreApi>(
        &mut self,
        core: &C,
        track: u32,
        word: u32,
        raw: u32,
    ) -> i32 {
        let owners = self
            .reg
            .params
            .consumers::<_, { crate::registry::MAX_PARAM }>(core);
        let status = match core.current_source() {
            0 => crate::paramapi::E_STATE,
            owner => match crate::paramapi::row_of_word(&owners, owner, word) {
                Some(k)
                    if track < crate::paramapi::TRACKS
                        && self.steps.set_scale(track as usize, k, raw) =>
                {
                    0
                }
                _ => crate::paramapi::E_ARG,
            },
        };
        if status != 0 {
            core.log(
                dkrt_sdk::logk::PARAM_REFUSED,
                dkrt_sdk::logk::F_ERROR,
                [1, status as u32, track, word, raw],
            );
        }
        status
    }

    /// One settle tick of the knob motions; `true` when a turning-ended countdown reached 0.
    pub fn settle_knobs(&mut self) -> bool {
        self.steps.settle()
    }

    /// The settle steps due at the block clock reading `blocks` (`dk_time_blocks`, the service file's tick passes it): one per whole 100 ms since the previous reading, each a
    /// `settle_knobs`. A counter that wraps counts through the difference of the readings; 0 (no counter in the image) settles nothing.
    pub fn settle_due(&mut self, blocks: u32) -> u32 {
        if blocks == 0 {
            return 0;
        }
        let last = self.settle_at.replace(blocks);
        let Some(last) = last else {
            return 0;
        };
        let due = self
            .settle_clock
            .advance(dkrt_sdk::time::blocks_to_ms(blocks.wrapping_sub(last)));
        // a long stall (the UI task not run for seconds) settles as many steps as a countdown can hold, no more
        for _ in 0..due.min(64) {
            self.steps.settle();
        }
        due
    }

    /// The click state of the machine page: the file's hooks and the exports `dk_machine_param_get` and `dk_machine_param_set` reach it here.
    pub fn clicks(&mut self) -> &mut Slots {
        &mut self.clicks
    }

    /// The click that waits for the UI pass, taken (the owner half of the file's tick; the file runs it outside, `Click::run`). Detach has dropped a click of an unloaded module.
    pub fn take_click<C: CoreApi>(&mut self, core: &C) -> Option<crate::slots::Click> {
        // SAFETY: reads the core's parameter rows
        unsafe {
            self.clicks.take_click(
                core,
                &self
                    .reg
                    .params
                    .consumers::<_, { crate::registry::MAX_PARAM }>(core),
            )
        }
    }

    /// The number of the first run-time machine type, for an owner made with `new` (`start` takes it from the image): the native pages are kept by their place in the range.
    pub fn set_first_reserved(&mut self, first: u32) {
        self.pages.set_first(first);
    }

    /// The native pages of the machines (the hooks of the service file look them up).
    pub fn pages(&self) -> &PageTable {
        &self.pages
    }

    /// The parking passes of absent numbers (read only).
    pub fn parking(&self) -> &Parking {
        &self.parking
    }

    /// One native page record of a consumer that came up (`Records::apply`): the walk's state and the last commit's callback arguments are the owner's.
    ///
    /// # Safety
    /// `body` holds the record's body (checked); `consumer` is the one `attach` filled the rows for.
    pub(crate) unsafe fn apply_native_page<C: CoreApi>(
        &mut self,
        core: &C,
        kind: u32,
        body: *const u8,
        consumer: &Consumer<'_>,
    ) -> i32 {
        self.applied.native_page(
            core,
            kind,
            body,
            consumer,
            self.builder.args(),
            &mut self.pages,
        )
    }

    /// What `attach` handed to the per-record `apply` (read only).
    pub fn applied(&self) -> &Applied {
        &self.applied
    }
}

mod carry;

impl Default for Machines {
    fn default() -> Machines {
        Machines::new()
    }
}

/// The result of an old-style check, apply or commit: 0 or a status code.
pub(crate) fn status(code: i32) -> Result<(), Status> {
    if code == OK {
        Ok(())
    } else {
        Err(code)
    }
}

/// The number of the first run-time machine type of the image's registry (the pages of the machines are kept by their place in that range).
///
/// # Safety
/// `core` gives the image tables.
unsafe fn first_reserved<C: CoreApi>(core: &C) -> u32 {
    let inf = dkrt_svc_rows::rows_info(core);
    if inf.is_null() {
        0
    } else {
        dkrt_abi::mem::iw(inf, dkrt_svc_rows::rows_info::w::M_DYN0)
    }
}

impl<C: CoreApi> Provider<C> for Machines {
    /// `init` points page-row strings into the state, so the state must not move after it is built: it is made in the slot and stays there.
    /// The state is made where it lives: all-zero bytes are valid for every field, and the gate is closed after (`Builder::init`) and the click state is written to its start
    /// value (the detector and the held flow are not zero). The file's `init` (bind the registry words into `DKRT_MF_TAB`, the hooks read it; `E_NO_REGISTRY` when the image has no usable `core/rows`) is this function. This is a fill and a few words, and no copy of the 5 KiB collection through the stack.
    fn start_in(core: &C, slot: &mut MaybeUninit<Machines>) -> Result<(), Status> {
        // SAFETY: as in `start_in`
        status(unsafe { info::bind(core) })?;
        // the table of the machines' parameter rows: its handle is issued only now, and the table is the owner of who leases each row
        let params = RowTable::open(core, PARAM_TABLE)?;
        let types = RowTable::open(core, TYPE_TABLE)?;
        // the image gives a stock order of the list and a registry that fits it (the getter's hook builds the list from the rows when it is called)
        #[cfg(not(feature = "peer-audio"))]
        if !unsafe { crate::list::Registry::bound() }.usable() {
            return Err(E_NO_REGISTRY);
        }
        #[cfg(feature = "peer-audio")]
        let voices =
            // SAFETY: as in `start_in`
            unsafe { crate::peer_voices::voices(core.info(dkrt_sdk::dsp_host::NAME_HASH).cast()) }
                .ok_or(dkrt_sdk::E_NO_DSP)?;
        let at = slot.as_mut_ptr();
        // SAFETY: every field of `Machines` is valid as zero bytes (integers, `None`, closed flags) once `init` has written the words that are not zero
        unsafe {
            at.write_bytes(0, 1);
            Builder::init(core::ptr::addr_of_mut!((*at).builder));
            core::ptr::addr_of_mut!((*at).clicks).write(Slots::new());
            core::ptr::addr_of_mut!((*at).glyphs).write(Glyphs::new());
            core::ptr::addr_of_mut!((*at).declared).write(Declared::new());
            (*at).reg.params = params;
            (*at).reg.types = types;
            (*at).reg.pages = RowTable::open(core, PAGE_TABLE).unwrap_or(RowTable::CLOSED);
            // the click ids of the encoders and the mode keys are the device's, resolved once here; a device without a profile has no click
            (*at).clicks.bind_device(core);
            #[cfg(feature = "peer-audio")]
            // made in the slot, field by field: its payload buffers (66 KiB) must never be built or moved on the task's stack
            crate::peer_voices::PeerVoices::init_in(
                core::ptr::addr_of_mut!((*at).peer_voices),
                voices,
            );
            (*at).pages.set_first(first_reserved(core));
        }
        Ok(())
    }

    /// A module's records are in: the reserved parameter, action, page and machine rows are filled (the native pages follow, record by record: `Records::apply`).
    fn attach(&mut self, core: &C, consumer: &Consumer<'_>) -> Result<(), Status> {
        // SAFETY: the registry words come from the image through the core
        let inf = unsafe { dkrt_svc_rows::rows_info(core) };
        if inf.is_null() {
            return if KINDS_MACHINES.iter().all(|&(kind, _)| {
                consumer
                    .records(dkrt_sdk::records::SERVICE_MACHINE, kind)
                    .next()
                    .is_none()
            }) {
                Ok(())
            } else {
                Err(E_NO_REGISTRY)
            };
        }
        // SAFETY: `consumer` holds a checked section; `inf` is the registry's table
        status(unsafe {
            self.applied.fill_rows(
                core,
                consumer,
                inf,
                self.builder.args(),
                &mut self.reg,
                &mut self.parking,
                &mut self.clicks,
                &mut self.glyphs,
                &mut self.steps,
            )
        })
    }

    // A machines module is torn down like any other (`can_stop` keeps its default): the loader's `DspPart::clear` (the voice row parked as a placeholder while the number is held)
    // and `detach` (the machine, page and parameter rows) are the teardown.
    fn detach(&mut self, core: &C, consumer: ConsumerId) {
        self.builder.end();
        // SAFETY: the rows are the registry's; `consumer` is a module record + 1
        unsafe {
            unload::remove(
                core,
                &mut self.reg,
                consumer.get(),
                &mut self.parking,
                &mut self.clicks,
                &mut self.glyphs,
                &mut self.pages,
                &mut self.steps,
            )
        }
    }

    /// The loader has put the firmware's sites back (the list patches and the rank hook restored) before `stop`: the machine selection view still caches the list it built with
    /// the patched list builder, so it is built again from the stock one. Nothing to do while the view does not exist.
    fn stop(&mut self, core: &C) {
        // SAFETY: the rows are the registry's; `refresh_view` reads the image's tables through the core and calls the firmware's builder
        unsafe {
            // no module is loaded; the rows this service holds (the placeholders) were rewritten by the table when it removed the service (`remove_owner`): the lifecycle vacates
            // a package before it calls `stop` (`a_package_is_vacated_before_its_stop_is_called`), so the view is built from rows that no longer point into this file
            // the page rows are a platform table too: their name and title went back to the image's static empty string with the rest of the row
            selection_view::refresh_view(core)
        }
    }

    fn settle(&mut self, core: &C, s: &SettleCtx) {
        // a new plan of the numbers: the parking state of the earlier one is not carried over
        self.parking.plan_changed();
        // SAFETY: `s` is the loader's plan of the numbers
        unsafe { assign::plan(core, s, self.carry.take()) }
    }

    fn reload_done(&mut self, core: &C) {
        // SAFETY: the rows and the registry are this service's; the core gives the image tables
        unsafe {
            // the placeholder rows whose number the sticky map no longer holds
            dsp::free_placeholders(core);
            // the machine rows of a pinned number whose module did not come back (a MISSING row with no voice row would play the first stock machine's sound): gap rows. A
            // number the map holds stays MISSING (E5d), and `tick` parks its voice row if it has none.
            let inf = dkrt_svc_rows::rows_info(core);
            if !inf.is_null() {
                let mut k = 0;
                while k < registry::MAX_MACH {
                    if self.parking.missing_rows() & (1 << k) != 0
                        && registry::mach_owner(core, &self.reg.types, k) == 0
                    {
                        unload::reset_machine_row(core, &mut self.reg, inf, k, false);
                    }
                    k += 1;
                }
            }
            self.parking.reload_over();
            // the machine selection view caches the list: build it again, after a failed load too (the cached list would keep an entry the rows no longer have)
            selection_view::refresh_view(core);
        }
    }
}

impl<C: CoreApi> Ticker<C> for Machines {
    fn tick(&mut self, core: &C, phase: u32) {
        if phase == tick_phase::LAST {
            // the peer's voices need no placeholder rows: the host plays silence for the machine type of a retired voice
            #[cfg(feature = "peer-audio")]
            if self.peer_voices.present() {
                return;
            }
            // SAFETY: the UI task runs the tick (the queued click is taken by the file's tick, outside the owner)
            unsafe {
                self.parking.park_absent(core, &mut self.reg);
            }
        }
    }
}

impl<C: CoreApi> Describe<C> for Machines {
    fn table_check(&self, _core: &C, used: &RecordMask, out: &mut TableFault) -> u32 {
        // SAFETY: reads the rows this crate owns
        unsafe { dsp::table_check(used, out) }
    }

    /// The five words of the MODULES reply for module record `who` - 1 (`modules::describe`); none for a module with no voice row, no machine type and no guard count.
    fn describe(core: &C, who: ConsumerId, out: &mut WordSink) {
        crate::modules::describe(core, who.get(), out)
    }
}

#[cfg(feature = "peer-audio")]
impl<C: CoreApi> dkrt_abi::provider::ProcessorPart<C> for Machines {
    const KIND: u32 = dkheader::peer_voice::MAGIC;

    fn check_processor(&self, _: &C, bytes: u32) -> Result<(), Status> {
        self.peer_voices.check(bytes as usize)
    }

    /// The voice is installed for the machine type the module's machine has in the tables (`key` is its machine key): the host plays it
    /// on every track whose machine type is that number.
    fn stage_processor(
        &mut self,
        core: &C,
        owner: ConsumerId,
        key: u32,
        bytes: &[u8],
    ) -> Result<(), Status> {
        let ty = crate::peer_voices::machine_type(core, key)?;
        self.peer_voices.stage(owner, key, ty, bytes)
    }

    fn activate_processor(&mut self, _: &C, owner: ConsumerId) -> Result<bool, Status> {
        let declared = &self.declared;
        self.peer_voices.activate(owner, |key| declared.ranges(key))
    }

    fn retire_processor(&mut self, _: &C, owner: ConsumerId) -> Result<bool, Status> {
        self.peer_voices.retire(owner)
    }
}
