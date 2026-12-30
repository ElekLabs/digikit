//! The owner object of the `machines` service. It holds the collection of the module that loads (`OpenCollection`), the click state of the machine
//! page (`ClickQueue`), the parking passes of absent numbers (`Parking`) and what `attach` hands to the per-record `apply` (`Applied`). The type numbers are `TypeNumbers` (its table is `DKRT_ASSIGN`), the voice rows `Voices`. The registry state is
//! the field `reg` (`RegState`); the guard's memory is a table the service keeps by name (`voice_faults::DKRT_GUARD`), and the image table the
//! assembler hooks read is `image_table::DKRT_MF_TAB`: README.md names the reader of each.
//! `Provider` (`start`, `attach`, `detach`, `settle`, `reload_done`), `Ticker` and `Describe` are here, in one block each; `machines/records_part.rs` and `machines/dsp_part.rs` hold the other two (`impl` blocks of the owner in its folder: the parts of the service import no owner).
use crate::controls::click_queue::ClickQueue;
use crate::controls::knob_turns::KnobTurns;
use crate::declared::OpenCollection;
use crate::machine_list::{image_table, selection_view};
use crate::module_records::apply::{Applied, Owners};
use crate::module_records::parking::Parking;
use crate::module_records::unload;
use crate::native_page::PageTable;
use crate::registry;
use crate::type_numbers::TypeNumbers;
use crate::voices::Voices;
use core::mem::MaybeUninit;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::provider::WordSink;
use dkrt_abi::provider::{Consumer, ConsumerId, Describe, Provider, Status, Ticker};
use dkrt_abi::record_mask::RecordMask;
use dkrt_abi::service::{tick_phase, SettleCtx, TableFault};
use dkrt_sdk::records::KINDS_MACHINES;
use dkrt_sdk::{E_NO_REGISTRY, OK};
use dkrt_svc_rows::rows_info::RegState;
use dkrt_svc_rows::RowTable;

/// The platform table of the machines' parameter rows (`runtime/platform/rows/module.toml`).
const PARAM_TABLE: &str = "machine_param_rows";
/// The platform table of the machine-type rows (`runtime/platform/rows/module.toml`).
const TYPE_TABLE: &str = "machine_types";
/// The platform table of the page rows of a device that keeps its machines' knobs in page rows (`runtime/platform/rows/module.toml`); a device without it has none.
const PAGE_TABLE: &str = "page_rows";

pub use crate::registry::Glyphs;

/// The machines service: nothing collected, no click queued, nothing parked. The file's cell holds the one instance (`Provider::start_in`).
pub struct Machines {
    /// The registry state only the owner reads: the parameter table, the owners of the page rows and the strings the firmware's rows point at.
    reg: RegState,
    open_collection: OpenCollection,
    clicks: ClickQueue,
    /// The glyph each parameter code draws in its cell (`dkrt-svc-bitmap::glyph`): the knob method of the Sound class reads it.
    glyphs: Glyphs,
    /// The declared range of each parameter row: the turn of a module's row steps by it (`steps`).
    steps: KnobTurns,
    /// The voice rows and the ranges the voice of each machine reads its words in.
    voices: Voices,
    parking: Parking,
    applied: Applied,
    /// The place, in its module's machine table, of the machine that holds each run-time type: the rows do not say it, and a parameter is read only on its machine.
    machine_units: [u8; crate::registry::MAX_MACH],
    /// What the file published outside the owner and takes back when the service stops (`at_stop`).
    at_stop: Option<fn()>,
    /// The type numbers of the machines, and the map a reload carried over.
    numbers: TypeNumbers,
    /// The native pages of the registered machines (`native_page/`): the hooks of the service file read it, and its descriptors are addresses of it, so it stays where the owner
    /// is made.
    pages: PageTable,
    /// The types in the machine list `start` built (`list`).
    #[cfg(feature = "peer-audio")]
    peer_voices: crate::voices::peer_voices::PeerVoices,
}

impl Machines {
    /// An owner with nothing collected, no action set and the gate closed over `numbers`; no image table is bound (`start` binds it).
    pub fn new(numbers: TypeNumbers) -> Machines {
        Machines {
            // SAFETY: all-zero bytes are the state of a registry with no row owned
            reg: unsafe { core::mem::zeroed() },
            open_collection: OpenCollection::new(),
            clicks: ClickQueue::new(),
            glyphs: Glyphs::new(),
            steps: KnobTurns::new(),
            voices: Voices::new(),
            parking: Parking::new(),
            applied: Applied::new(),
            machine_units: [0; crate::registry::MAX_MACH],
            at_stop: None,
            numbers,
            pages: PageTable::new(0),
            #[cfg(feature = "peer-audio")]
            peer_voices: crate::voices::peer_voices::PeerVoices::absent(),
        }
    }

    /// What `start_in` takes from the image's registry, for a host that binds no image table: the row tables, the click ids and the first reserved page.
    #[cfg(any(test, feature = "test-support"))]
    pub fn open_rows<C: CoreApi>(&mut self, core: &C) -> Result<(), Status> {
        self.reg.params = RowTable::open(core, PARAM_TABLE)?;
        self.reg.types = RowTable::open(core, TYPE_TABLE)?;
        self.reg.pages = RowTable::open(core, PAGE_TABLE).unwrap_or(RowTable::CLOSED);
        self.clicks.bind_device(core);
        // SAFETY: the registry words of the image, or none
        self.pages.set_first(unsafe { first_reserved(core) });
        Ok(())
    }

    /// Have `undo` run when the service stops: the file takes back what it gave the runtime outside this owner, such as the playhead's selected track. The last one given
    /// stays, so it is safe to repeat.
    pub fn at_stop(&mut self, undo: fn()) {
        self.at_stop = Some(undo);
    }

    /// The collection of the module that loads.
    pub fn open_collection(&mut self) -> &mut OpenCollection {
        &mut self.open_collection
    }

    /// The registry state (the parameter table, the owners of the page rows, the strings of the machine, parameter and page rows).
    pub fn reg(&self) -> &RegState {
        &self.reg
    }

    /// The commit of the open module's collection: the free rows it needs are read from the registry state.
    ///
    /// # Safety
    /// `c` is the loader's commit context.
    pub(crate) unsafe fn commit_collection<C: CoreApi>(
        &mut self,
        core: &C,
        module: usize,
        c: &dkrt_abi::service::ModuleCommitCtx,
    ) -> i32 {
        let lists = self.steps.free_lists();
        self.open_collection.commit(
            core,
            &self.reg,
            &self.numbers,
            module,
            c,
            (&mut self.voices, lists),
        )
    }

    /// The owner has opened `params` (`RowTable::open` inside `start_in`): the host test of the service file, whose stub image has no registry for a real start, gives the owner made by hand the table.
    #[cfg(any(test, feature = "test-support"))]
    pub fn bind_params_for_test(&mut self, params: RowTable) {
        self.reg.params = params;
    }

    /// Register page 0 of the first reserved type with encoder 3 bound to parameter code `code`: the host test of the service file has no loaded module that registers one.
    #[cfg(any(test, feature = "test-support"))]
    pub fn register_page_for_test(&mut self, code: u32) {
        let mut bindings = [[0u32; 3]; crate::native_page::ENCODERS];
        bindings[0] = [1, code, 3];
        self.pages
            .register(
                0,
                0,
                1,
                0,
                b"T",
                1,
                1,
                &bindings,
                &[],
                0,
                false,
                Default::default(),
            )
            .expect("register");
    }

    /// The glyph of each parameter code: the knob method of the Sound class reads it, `apply` writes it.
    pub fn glyphs(&mut self) -> &mut Glyphs {
        &mut self.glyphs
    }

    /// The range, feel and bounds of the parameter rows, for a test that declares one without a commit (`apply` writes them in the service).
    #[cfg(any(test, feature = "test-support"))]
    pub fn steps(&mut self) -> &mut KnobTurns {
        &mut self.steps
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

    /// The row of the module parameter row with code `code`, or `None` when no loaded module owns that row: the turn of the machine page steps such a row itself.
    unsafe fn row_of<C: CoreApi>(&self, core: &C, code: u32) -> Option<usize> {
        (self.reg.params.consumer(core, code) != 0)
            .then_some(code.wrapping_sub(crate::registry::param_first(core)) as usize)
    }

    /// The range of the module parameter row with code `code`, or `None` when no loaded module owns that row.
    ///
    /// # Safety
    /// Reads the core's parameter rows.
    pub unsafe fn row_range<C: CoreApi>(&self, core: &C, code: u32) -> Option<(i32, i32)> {
        self.steps.range(self.row_of(core, code)?)
    }

    /// The code of the row the bound of the module parameter row with code `code` names (`dk_machine_param_set_bound`), for the caller to read its stored word: `None` for a row no
    /// module owns, `Some(0)` for one with no bound (no row has the code 0).
    ///
    /// # Safety
    /// Reads the core's parameter rows.
    pub unsafe fn row_partner<C: CoreApi>(&self, core: &C, code: u32) -> Option<u32> {
        let k = self.row_of(core, code)?;
        Some(self.steps.partner(k).map_or(0, |p| {
            crate::registry::param_first(core).wrapping_add(p as u32)
        }))
    }

    /// The raw value of the module parameter row with code `code` after a turn of `counts` (with the event's coarse byte) of the encoder `encoder` from `value`, stepped by the
    /// row's curve and the page's scale, clamped to its range and held against `partner` (the stored word of the row `row_partner` named), at the block clock reading `blocks`
    /// (`dk_time_blocks`, 0 without a counter: the row's motion settles itself from it); `None` when no loaded module owns that row.
    ///
    /// # Safety
    /// Reads the core's parameter rows.
    pub unsafe fn row_turn<C: CoreApi>(
        &mut self,
        core: &C,
        code: u32,
        encoder: u32,
        (counts, coarse): (i32, bool),
        (value, partner): (i32, Option<i32>),
        blocks: u32,
    ) -> Option<i32> {
        let k = self.row_of(core, code)?;
        self.steps.turn(
            k,
            encoder as usize,
            blocks,
            (counts, coarse),
            value,
            partner,
        )
    }

    /// Before a turn of the module parameter row with code `code`: the row of the list the turn wakes, as a code (`KnobTurns::woken_list`). None for any other row.
    ///
    /// # Safety
    /// Reads the core's parameter rows.
    pub unsafe fn row_list<C: CoreApi>(&self, core: &C, code: u32) -> Option<u32> {
        let k = self.steps.woken_list(self.row_of(core, code)?)?;
        Some(crate::registry::param_first(core).wrapping_add(k as u32))
    }

    /// `KnobTurns::wake` by parameter codes: the list of code `list` holds `listed`.
    ///
    /// # Safety
    /// Reads the core's parameter rows.
    pub unsafe fn wake<C: CoreApi>(
        &self,
        core: &C,
        list: u32,
        listed: i32,
        mut write: impl FnMut(u32, i32),
    ) {
        let first = crate::registry::param_first(core);
        if let Some(k) = self.row_of(core, list) {
            self.steps
                .wake(k, listed, |row, raw| write(first + row as u32, raw));
        }
    }

    /// A page is drawn on the machine page: every turn scale is back to the default, and the page sets its own while it draws.
    pub fn clear_page_scales(&mut self) {
        self.steps.clear_page();
    }

    /// `dk_machine_page_set_turn_scale`, owner half: the encoder `slot` of the page being drawn steps `raw` words for each emitted step. The status the call answers: 0, or
    /// `E_ARG` for a slot out of the page or a scale out of 1 ..= 256 (logged).
    ///
    /// # Safety
    /// Logs through the core.
    pub unsafe fn set_page_turn_scale<C: CoreApi>(&mut self, core: &C, slot: u32, raw: u32) -> i32 {
        if self.steps.set_scale(slot as usize, raw) {
            return 0;
        }
        core.log(
            dkrt_sdk::logk::PARAM_REFUSED,
            dkrt_sdk::logk::F_ERROR,
            [1, crate::controls::knob_turns::E_ARG as u32, 0, slot, raw],
        );
        crate::controls::knob_turns::E_ARG
    }

    /// The click state of the machine page: the file's hooks and its tick reach it here.
    pub fn clicks(&mut self) -> &mut ClickQueue {
        &mut self.clicks
    }

    /// The click that waits for the UI pass, taken (the owner half of the file's tick; the file runs it outside, `Click::run`). Detach has dropped a click of an unloaded module.
    pub fn take_click<C: CoreApi>(
        &mut self,
        core: &C,
    ) -> Option<crate::controls::click_queue::Click> {
        self.clicks.take_click(
            core,
            &self
                .reg
                .params
                .consumers::<_, { crate::registry::MAX_PARAM }>(core),
        )
    }

    /// The declared range of the parameter row `k`, as the knob steps by it.
    pub(crate) fn declared_range(&self, k: usize) -> Option<(i32, i32)> {
        self.steps.range(k)
    }

    /// The place in its module's machine table of the machine in machine row `k`, one a module leases.
    pub(crate) fn machine_unit(&self, k: usize) -> u8 {
        self.machine_units[k]
    }

    /// The number of the first run-time machine type, for an owner made with `new` (`start` takes it from the image): the native pages are kept by their place in the range.
    pub fn set_first_reserved(&mut self, first: u32) {
        self.pages.set_first(first);
    }

    /// The native pages of the machines (the hooks of the service file look them up).
    pub fn pages(&self) -> &PageTable {
        &self.pages
    }

    /// The voice rows and declared ranges (read only).
    pub fn voices(&self) -> &Voices {
        &self.voices
    }

    /// The voices, for a host test to seed rows (`VoiceRows::load`).
    #[cfg(any(test, feature = "test-support"))]
    pub fn voices_mut(&mut self) -> &mut Voices {
        &mut self.voices
    }

    /// The type numbers (read only).
    pub fn numbers(&self) -> &TypeNumbers {
        &self.numbers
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
            &self.numbers,
            (kind, body),
            consumer,
            self.open_collection.args(),
            &mut self.pages,
        )
    }

    /// What `attach` handed to the per-record `apply` (read only).
    pub fn applied(&self) -> &Applied {
        &self.applied
    }
}

mod carry;
mod dsp_part;
mod records_part;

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
    /// The state is made where it lives: all-zero bytes are valid for every field, and the gate is closed after (`OpenCollection::init`) and the click state is written to its start
    /// value (the detector and the held flow are not zero). The file's `init` (bind the registry words into `DKRT_MF_TAB`, the hooks read it; `E_NO_REGISTRY` when the image has no usable `core/rows`) is this function. This is a fill and a few words, and no copy of the 5 KiB collection through the stack.
    fn start_in(core: &C, slot: &mut MaybeUninit<Machines>) -> Result<(), Status> {
        // SAFETY: as in `start_in`
        status(unsafe { image_table::bind(core) })?;
        // the table of the machines' parameter rows: its handle is issued only now, and the table is the owner of who leases each row
        let params = RowTable::open(core, PARAM_TABLE)?;
        let types = RowTable::open(core, TYPE_TABLE)?;
        // the image gives a stock order of the list and a registry that fits it (the getter's hook builds the list from the rows when it is called)
        #[cfg(not(feature = "peer-audio"))]
        if !unsafe { crate::machine_list::MachineList::bound() }.usable() {
            return Err(E_NO_REGISTRY);
        }
        #[cfg(feature = "peer-audio")]
        let voices =
            // SAFETY: as in `start_in`
            unsafe { crate::voices::peer_voices::voices(core.info(dkrt_sdk::dsp_host::NAME_HASH).cast()) }
                .ok_or(dkrt_sdk::E_NO_DSP)?;
        let at = slot.as_mut_ptr();
        // SAFETY: every field of `Machines` is valid as zero bytes (integers, `None`, closed flags) once `init` has written the words that are not zero
        unsafe {
            at.write_bytes(0, 1);
            OpenCollection::init(core::ptr::addr_of_mut!((*at).open_collection));
            // the file has one owner: the service starts one at a time
            TypeNumbers::init_in(core::ptr::addr_of_mut!((*at).numbers));
            core::ptr::addr_of_mut!((*at).clicks).write(ClickQueue::new());
            core::ptr::addr_of_mut!((*at).glyphs).write(Glyphs::new());
            // every voice row is free before the first claim
            Voices::init_in(core::ptr::addr_of_mut!((*at).voices));
            (*at).reg.params = params;
            (*at).reg.types = types;
            (*at).reg.pages = RowTable::open(core, PAGE_TABLE).unwrap_or(RowTable::CLOSED);
            // the click ids of the encoders and the mode keys are the device's, resolved once here; a device without a profile has no click
            (*at).clicks.bind_device(core);
            #[cfg(feature = "peer-audio")]
            // made in the slot, field by field: its payload buffers (66 KiB) must never be built or moved on the task's stack
            crate::voices::peer_voices::PeerVoices::init_in(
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
                self.open_collection.args(),
                Owners {
                    reg: &mut self.reg,
                    numbers: &self.numbers,
                    voices: &self.voices,
                    parking: &mut self.parking,
                    clicks: &mut self.clicks,
                    glyphs: &mut self.glyphs,
                    steps: &mut self.steps,
                    machine_units: &mut self.machine_units,
                },
            )
        })
    }

    /// Never once it is up: it keeps the silent placeholders of the machines that are missing. A track still set to one of its numbers would reach stock code with a type
    /// that stock does not know.
    fn can_leave(&self, _core: &C) -> bool {
        false
    }

    // A machines module is torn down like any other (`can_stop` keeps its default): the loader's `DspPart::clear` (the voice row parked as a placeholder while the number is held)
    // and `detach` (the machine, page and parameter rows) are the teardown.
    fn detach(&mut self, core: &C, consumer: ConsumerId) {
        self.open_collection.end();
        // SAFETY: the rows are the registry's; `consumer` is a module record + 1
        unsafe {
            unload::remove(
                core,
                &mut self.reg,
                (&self.numbers, &self.voices),
                consumer.get(),
                |k, hold| self.parking.row_removed(k, hold),
                (&mut self.clicks, &mut self.glyphs, &mut self.steps),
                &mut self.pages,
            )
        }
    }

    /// The loader has put the firmware's sites back (the list patches and the rank hook restored) before `stop`: the machine selection view still caches the list it built with
    /// the patched list builder, so it is built again from the stock one. Nothing to do while the view does not exist.
    fn stop(&mut self, core: &C) {
        if let Some(undo) = self.at_stop.take() {
            undo();
        }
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
        unsafe { self.numbers.plan(core, s) }
    }

    fn reload_done(&mut self, core: &C) {
        // SAFETY: the rows and the registry are this service's; the core gives the image tables
        unsafe {
            // the placeholder rows whose number the sticky map no longer holds
            self.voices.free_placeholders(core, &self.numbers);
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
                self.parking
                    .park_absent(core, &mut self.reg, &self.numbers, &mut self.voices);
            }
        }
    }
}

impl<C: CoreApi> Describe<C> for Machines {
    fn table_check(&self, _core: &C, used: &RecordMask, out: &mut TableFault) -> u32 {
        self.voices.table_check(used, out)
    }

    /// The five words of the MODULES reply for module record `who` - 1 (`module_report::describe`); none for a module with no voice row, no machine type and no guard count.
    fn describe(core: &C, who: ConsumerId, out: &mut WordSink) {
        crate::module_report::describe(core, who.get(), out)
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
        let ty = crate::voices::peer_voices::machine_type(&self.numbers, core, key)?;
        self.peer_voices.stage(owner, key, ty, bytes)
    }

    fn activate_processor(&mut self, _: &C, owner: ConsumerId) -> Result<bool, Status> {
        let voices = &self.voices;
        self.peer_voices.activate(owner, |key| voices.ranges(key))
    }

    fn retire_processor(&mut self, _: &C, owner: ConsumerId) -> Result<bool, Status> {
        self.peer_voices.retire(owner)
    }
}
