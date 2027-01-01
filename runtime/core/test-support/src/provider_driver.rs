//! The provider side of the contract suite: an owner object driven through the part tables of its `ProviderRow`, as the runtime calls them (`ProviderHandle`), over a
//! `FakeCore`. `RowBuilder` makes the row the way `service!` does (the parts a service adopts, each table from `of::<P, FakeCore>()`), and [`ProviderDriver`] is the
//! [`Driver`] of the suite over it. The old static-callback suite and this one are one body (`contract::run`).
use crate::contract::{run, Fixture};
use crate::driver::{Driver, Subject};
use crate::service_tables::{rows_after_stop, starting, SERVICE_PACKAGE};
use crate::subject::SubjectGuard;
use crate::FakeCore;
use core::ffi::c_void;
use core::ops::Range;
use dkrt_abi::dsp::{DspSec, Job};
use dkrt_abi::keys::KeysCopy;
use dkrt_abi::provider::{
    Command, CommandV1, Describe, DescribeV1, DeviceKnobStore, DeviceKnobStoreV1,
    DeviceKnobStoreV2, DspPart, DspV1, LifecycleV1, ParameterStore, ParameterStoreV1, PartRef,
    Payloads, PayloadsV1, Provider, ProviderHandle, ProviderRow, Query, QueryV1, Records,
    RecordsV2, State, StateV1, Status, TickV1, Ticker, COMMAND_NEWEST, DESCRIBE_NEWEST,
    DEVICE_KNOBS_NEWEST, DSP_NEWEST, LIFECYCLE_NEWEST, PARAMETERS_NEWEST, PART_COMMAND,
    PART_DESCRIBE, PART_DEVICE_KNOBS, PART_DSP, PART_LIFECYCLE, PART_PARAMETERS, PART_PAYLOADS,
    PART_QUERY, PART_RECORDS, PART_STATE, PART_TICK, PAYLOADS_NEWEST, QUERY_NEWEST, RECORDS_NEWEST,
    STATE_NEWEST, TICK_NEWEST,
};
use dkrt_abi::record_mask::RecordMask;
use dkrt_abi::service::{
    ApplyCtx, CheckCtx, Claim, Declare, ModuleCommitCtx, Problem, RowWrite, SettleCtx, TableFault,
};
use dkrt_sdk::fault::DIAG_WORDS;
use std::boxed::Box;
use std::vec::Vec;

type Validate = fn(u32, &[&[u8]], &mut dyn FnMut(Problem));

fn accepts(_: u32, _: &[&[u8]], _: &mut dyn FnMut(Problem)) {}

fn leak<T>(table: T) -> *const () {
    Box::leak(Box::new(table)) as *const T as *const ()
}

/// The row of an owner object `P` over `FakeCore`, built like the `service!` macro builds it: the lifecycle part and the parts `P` adopts.
pub struct RowBuilder<P> {
    name: &'static str,
    kinds: &'static [(u32, u32)],
    parts: Vec<PartRef>,
    validate: Validate,
    stop: unsafe fn(*mut c_void, &FakeCore),
    _p: core::marker::PhantomData<P>,
}

unsafe fn stop_of<P: Provider<FakeCore>>(instance: *mut c_void, core: &FakeCore) {
    let mut boxed = Box::from_raw(instance as *mut P);
    core.within(|| P::stop(&mut boxed, core));
    core.addresses().release(instance as *mut u8);
    // the lifecycle rewrites a stopped service's rows to the vacant values (`PlatformTables::remove_owner`)
    core.tables().vacate(SERVICE_PACKAGE, true);
}

impl<P: Provider<FakeCore> + 'static> RowBuilder<P> {
    /// A row for the service `name` with the lifecycle part.
    pub fn new(name: &'static str) -> RowBuilder<P> {
        RowBuilder {
            name,
            kinds: &[],
            parts: std::vec![PartRef::new(
                PART_LIFECYCLE,
                LIFECYCLE_NEWEST,
                leak(LifecycleV1::of::<P, FakeCore>())
            )],
            validate: accepts,
            stop: stop_of::<P>,
            _p: core::marker::PhantomData,
        }
    }

    /// Adopt the records part for the kinds `kinds` (kind, whole record length).
    pub fn records(mut self, kinds: &'static [(u32, u32)]) -> Self
    where
        P: Records<FakeCore>,
    {
        self.kinds = kinds;
        self.validate = <P as Records<FakeCore>>::validate;
        self.parts.push(PartRef::new(
            PART_RECORDS,
            RECORDS_NEWEST,
            leak(RecordsV2::of::<P, FakeCore>(kinds)),
        ));
        self
    }

    pub fn dsp(mut self) -> Self
    where
        P: DspPart<FakeCore>,
    {
        self.parts.push(PartRef::new(
            PART_DSP,
            DSP_NEWEST,
            leak(DspV1::of::<P, FakeCore>()),
        ));
        self
    }

    pub fn tick(mut self) -> Self
    where
        P: Ticker<FakeCore>,
    {
        self.parts.push(PartRef::new(
            PART_TICK,
            TICK_NEWEST,
            leak(TickV1::of::<P, FakeCore>()),
        ));
        self
    }

    pub fn query(mut self) -> Self
    where
        P: Query<FakeCore>,
    {
        self.parts.push(PartRef::new(
            PART_QUERY,
            QUERY_NEWEST,
            leak(QueryV1::of::<P, FakeCore>()),
        ));
        self
    }

    pub fn command(mut self) -> Self
    where
        P: Command<FakeCore>,
    {
        self.parts.push(PartRef::new(
            PART_COMMAND,
            COMMAND_NEWEST,
            leak(CommandV1::of::<P, FakeCore>()),
        ));
        self
    }

    pub fn payloads(mut self) -> Self
    where
        P: Payloads<FakeCore>,
    {
        self.parts.push(PartRef::new(
            PART_PAYLOADS,
            PAYLOADS_NEWEST,
            leak(PayloadsV1::of::<P, FakeCore>()),
        ));
        self
    }

    pub fn describe(mut self) -> Self
    where
        P: Describe<FakeCore>,
    {
        self.parts.push(PartRef::new(
            PART_DESCRIBE,
            DESCRIBE_NEWEST,
            leak(DescribeV1::of::<P, FakeCore>()),
        ));
        self
    }

    /// Adopt the parameter store part.
    pub fn parameters(mut self) -> Self
    where
        P: ParameterStore<FakeCore>,
    {
        self.parts.push(PartRef::new(
            PART_PARAMETERS,
            PARAMETERS_NEWEST,
            leak(ParameterStoreV1::of::<P, FakeCore>()),
        ));
        self
    }

    /// Adopt the knob store part.
    pub fn device_knobs(mut self) -> Self
    where
        P: DeviceKnobStore<FakeCore>,
    {
        self.parts.push(PartRef::new(
            PART_DEVICE_KNOBS,
            DEVICE_KNOBS_NEWEST,
            leak(DeviceKnobStoreV2::of::<P, FakeCore>()),
        ));
        self
    }

    /// Adopt the knob store part as a service of version 1 of it has it: no `code`.
    pub fn device_knobs_v1(mut self) -> Self
    where
        P: DeviceKnobStore<FakeCore>,
    {
        self.parts.push(PartRef::new(
            PART_DEVICE_KNOBS,
            1,
            leak(DeviceKnobStoreV1::of::<P, FakeCore>()),
        ));
        self
    }

    /// Adopt the state part.
    pub fn state(mut self) -> Self
    where
        P: State<FakeCore>,
    {
        self.parts.push(PartRef::new(
            PART_STATE,
            STATE_NEWEST,
            leak(StateV1::of::<P, FakeCore>()),
        ));
        self
    }

    /// Start the owner object over `core` (`Provider::start_in`, in its box) and resolve the row for it, as the runtime does after `dk_provider_declare_row`.
    pub fn start(self, core: &FakeCore) -> Result<Started, Status> {
        // started where it lives (`start_in`, as the file's `init` does): a service whose rows point into its own state must not be moved after `start`
        let mut slot = Box::new(core::mem::MaybeUninit::<P>::uninit());
        start_in_as_service(core, &mut slot)?;
        let instance = Box::into_raw(slot) as *mut c_void;
        let parts: &'static [PartRef] = Box::leak(self.parts.into_boxed_slice());
        let row: &'static ProviderRow = Box::leak(Box::new(ProviderRow::new(
            dkrt_abi::provider::name_hash(self.name),
            parts,
        )));
        // SAFETY: the row, its parts and tables are leaked boxes; the instance is live until `stop`.
        let handle = unsafe { ProviderHandle::resolve(row, 0..usize::MAX, instance) };
        match handle {
            Ok(handle) => Ok(Started {
                handle,
                instance,
                validate: self.validate,
                stop: self.stop,
            }),
            Err(e) => {
                // SAFETY: the instance was made above and nothing else holds it.
                unsafe { (self.stop)(instance, core) };
                Err(e)
            }
        }
    }
}

/// A started owner object and its resolved row.
pub struct Started {
    handle: ProviderHandle,
    instance: *mut c_void,
    validate: Validate,
    stop: unsafe fn(*mut c_void, &FakeCore),
}

impl Started {
    /// The row resolved for the instance: what the runtime keeps of the service.
    pub fn handle(&self) -> ProviderHandle {
        self.handle
    }

    /// The device addresses of the owner object, as `core`'s map placed it at the start.
    pub(crate) fn owner_range(&self, core: &FakeCore) -> Range<u32> {
        core.addresses()
            .range_of(self.instance as *const u8)
            .expect("the owner object is placed at its start")
    }

    /// `Provider::stop` of the instance: it is gone after.
    pub(crate) fn stop(self, core: &FakeCore) {
        // SAFETY: the instance is the one `start` made; `self` is consumed, so nothing calls it again.
        unsafe { (self.stop)(self.instance, core) }
    }
}

/// How a service says which parts it adopts: its owner object and the row of `RowBuilder`.
pub trait Recipe {
    type P: Provider<FakeCore> + 'static;
    /// The name of the service.
    const NAME: &'static str;
    /// The name the row is made under: `NAME`, unless the recipe reads it from somewhere else than a constant (the suite macro reads it from the manifest).
    fn name() -> &'static str {
        Self::NAME
    }
    fn parts(b: RowBuilder<Self::P>) -> RowBuilder<Self::P>;

    /// The work of the service that goes on after a call. No default: a service whose work nobody named would be freed under it.
    const WORK: crate::contract::Work;

    /// Why `import(None)` does not give the state of a fresh copy, when the service decides otherwise (it then starts from what a run-time start cannot know).
    const NONE_STARTS_DIFFERENTLY: Option<&'static str> = None;

    /// Whether the driver does what the lifecycle does after a module's `detach`: vacate the rows the module leased (`vacate_consumer`). A service that writes rows through the platform
    /// tables says `true`, so its contract suite sees them free after an unload; a test that drives the lifecycle's vacate itself leaves it `false`.
    const VACATES_ON_DETACH: bool = false;

    /// Change the state the service carries over a reload, on the old copy before it exports: `true` when it did. A service that adopts the state part gives it, so a state
    /// that two fresh copies share cannot let a no-op `import` pass the round trip.
    fn change_state(_: &mut Self::P) -> bool {
        false
    }
}

/// The cases of the contract for the provider `R` describes, on the profile of `f`.
pub fn provider_contract<R: Recipe>(f: &Fixture) {
    // each case takes the suite lock itself (`run`, `state_round_trip`, `rows_after_stop`), so none runs on the statics while another parallel test has them
    run::<Provided<R>>(f);
    state_round_trip::<R>(f);
    rows_after_stop::<R>(f);
    crate::contract::unload_in_the_middle_of_its_work::<R>(f);
    for line in crate::contract::take_not_applicable() {
        std::println!("not applicable: {line}");
    }
}

/// The state part of a service that adopts it (nothing to check otherwise): what one copy exports another takes and exports again as it was, the bytes fit the room
/// `export_max` asked for, and `import(None)` gives the start state of a fresh copy. The runtime's own checks (name, version range) are the loader's and sit in its tests.
pub fn state_round_trip<R: Recipe>(f: &Fixture) {
    let _g = crate::contract::locked();
    // the core of the fixture's profile and image: a service that binds an image table at its start (lfo, machines) is refused with `E_NO_REGISTRY` on a bare core
    let mut core = FakeCore::new();
    core.device = f.device;
    (f.image)(&mut core);
    let start = |core: &FakeCore| {
        R::parts(RowBuilder::<R::P>::new(R::name()))
            .start(core)
            .unwrap_or_else(|e| panic!("{}: start refused with {e}", R::name()))
    };
    // each copy has a core of its own: a service that takes a row of a shared table under one key cannot start twice on one image
    let mut other = FakeCore::new();
    other.device = f.device;
    (f.image)(&mut other);
    let (old, new) = (start(&core), start(&other));
    let Some((version, from)) = old.handle.state_versions() else {
        crate::contract::not_applicable(
            R::name(),
            "the state round trip",
            "the row has no state part",
        );
        return;
    };
    assert!(
        from <= version,
        "{}: the range of the state part is empty",
        R::name()
    );
    let c = cptr(&core);
    let export = |s: &Started| unsafe {
        let mut out = std::vec![0u8; s.handle.state_export_max(c)];
        let n = s.handle.state_export(c, &mut out);
        out.truncate(n);
        out
    };
    let fresh = export(&new);
    let changed = R::change_state(unsafe { &mut *(old.instance as *mut R::P) });
    let bytes = export(&old);
    if !changed {
        crate::contract::not_applicable(
            R::name(),
            "a changed state exports other bytes",
            "the recipe's `change_state` changes nothing",
        );
    }
    if changed {
        assert_ne!(
            bytes,
            fresh,
            "{}: `change_state` did not change what the part exports",
            R::name()
        );
    }
    // a copy that took the old copy's bytes exports them again
    assert_eq!(
        unsafe { new.handle.state_import(c, Some((version, &bytes))) },
        dkrt_sdk::OK,
        "{}",
        R::name()
    );
    assert_eq!(
        export(&new),
        bytes,
        "{}: import then export is the same bytes",
        R::name()
    );
    // no bytes: the start state of a fresh copy
    assert_eq!(
        unsafe { new.handle.state_import(c, None) },
        dkrt_sdk::OK,
        "{}",
        R::name()
    );
    if R::NONE_STARTS_DIFFERENTLY.is_none() {
        assert_eq!(
            export(&new),
            fresh,
            "{}: import(None) is the fresh state",
            R::name()
        );
    }
}

/// A provider as the subject of a suite case: `Lifecycle::<Provided<R>>`.
pub struct Provided<R: Recipe>(core::marker::PhantomData<R>);

impl<R: Recipe> Subject for Provided<R> {
    type Driver = ProviderDriver<R>;
}

/// The suite's [`Driver`] over a started provider: every call goes through the part tables of its row.
pub struct ProviderDriver<R: Recipe> {
    started: Started,
    /// The instance as the `subject` of the fixture's functions, while the driver lives.
    _subject: SubjectGuard,
    _r: core::marker::PhantomData<R>,
}

fn cptr(core: &FakeCore) -> *const c_void {
    core as *const FakeCore as *const c_void
}

impl<R: Recipe> ProviderDriver<R> {
    /// The handle the runtime would keep for the provider.
    pub fn handle(&self) -> &ProviderHandle {
        &self.started.handle
    }

    /// The owner object, for a test that reads what a part function changed.
    pub fn with_instance<T>(&self, f: impl FnOnce(&mut R::P) -> T) -> T {
        // SAFETY: the instance is the `R::P` that `start` made, live until `stop`; a test runs one call at a time.
        f(unsafe { &mut *(self.started.handle.instance() as *mut R::P) })
    }

    /// The query part's call (`ProviderHandle::query`) with `core`: the length of the reply or a negative status.
    pub unsafe fn query(&self, core: &FakeCore, op: u32, req: &[u8], reply: &mut [u8]) -> i32 {
        core.within(|| self.handle().query(cptr(core), op, req, reply))
    }

    /// The command part's call (`ProviderHandle::command`) with `core`: the length of the reply or a negative status.
    ///
    /// # Safety
    ///
    /// The core and the row tables must be live for the call, as for every part call.
    pub unsafe fn command(&self, core: &FakeCore, op: u32, req: &[u8], reply: &mut [u8]) -> i32 {
        self.handle().command(cptr(core), op, req, reply)
    }

    /// `Provider::stop` (the file's `fini`): the instance is gone after.
    pub fn stop(self, core: &FakeCore) {
        // SAFETY: the instance is the one `start` made; `self` is consumed, so nothing calls it again.
        unsafe { (self.started.stop)(self.started.handle.instance(), core) }
    }
}

/// Start the owner object of `P` over `core` where it lives, in a box that keeps its address (`Provider::start_in`, as the file's `init` does): for a host test that has no row.
pub fn start_boxed<P: Provider<FakeCore>>(core: &FakeCore) -> Result<OwnerBox<P>, Status> {
    let mut slot = Box::new(core::mem::MaybeUninit::<P>::uninit());
    start_in_as_service(core, &mut slot)?;
    // SAFETY: `start_in` wrote the whole value; `MaybeUninit<T>` and `T` have one layout
    let boxed = unsafe { Box::from_raw(Box::into_raw(slot) as *mut P) };
    Ok(OwnerBox::new(boxed, core))
}

impl<R: Recipe> Driver for ProviderDriver<R> {
    fn start(core: &FakeCore) -> Self {
        let started = R::parts(RowBuilder::<R::P>::new(R::name()))
            .start(core)
            .unwrap_or_else(|e| panic!("{}: start refused with {e}", R::name()));
        let _subject = SubjectGuard::publish(started.handle.instance() as *mut R::P);
        ProviderDriver {
            started,
            _subject,
            _r: core::marker::PhantomData,
        }
    }
    fn owner(&self, core: &FakeCore) -> Option<Range<u32>> {
        Some(self.started.owner_range(core))
    }
    fn validate_records(&self, kind: u32, bodies: &[&[u8]], report: &mut dyn FnMut(Problem)) {
        (self.started.validate)(kind, bodies, report)
    }
    unsafe fn teardown_refusal(&self, core: &FakeCore, _owner: u8) -> i32 {
        core.within(|| self.handle().can_stop(cptr(core)))
    }
    unsafe fn live_done(&self, core: &FakeCore) {
        core.within(|| self.handle().reload_done(cptr(core)))
    }
    unsafe fn declare(&self, d: &mut Declare) {
        for &(kind, len) in self.handle().kinds() {
            d.kind(kind, len);
        }
    }
    unsafe fn check(&self, core: &FakeCore, step: u32, c: &CheckCtx) -> i32 {
        core.within(|| self.handle().check(cptr(core), step, c))
    }
    unsafe fn apply(&self, core: &FakeCore, c: &ApplyCtx) -> i32 {
        core.within(|| self.handle().attach(cptr(core), c))
    }
    unsafe fn attach_without_records(&self, core: &FakeCore, owner: u8) {
        let c = ApplyCtx {
            owner,
            reg: core::ptr::null(),
            base: 0,
            // the module is at base 0 and its fake image is as far as a fixture puts words (`FakeCore::mem`): 1 MiB covers it
            size: 0x10_0000,
        };
        core.within(|| self.handle().attach(cptr(core), &c));
    }
    unsafe fn apply_record(
        &self,
        core: &FakeCore,
        kind: u32,
        body: *const u8,
        c: &ApplyCtx,
    ) -> i32 {
        core.within(|| self.handle().apply_record(cptr(core), kind, body, c))
    }
    unsafe fn remove(&self, core: &FakeCore, owner: u8) {
        core.within(|| self.handle().detach(cptr(core), owner));
        if R::VACATES_ON_DETACH {
            // the lifecycle vacates a stopped module's rows after its detach (`PlatformTables::vacate_consumer`)
            core.tables()
                .vacate(dkrt_abi::package::PackageId(owner.wrapping_sub(1)), false);
        }
    }
    unsafe fn attribute(&self, core: &FakeCore, site: u32, id: u32) -> Option<usize> {
        core.within(|| self.handle().attribute(cptr(core), site, id))
    }
    unsafe fn diag(&self, core: &FakeCore, words: &[u32; DIAG_WORDS]) {
        core.within(|| self.handle().diag(cptr(core), words))
    }
    unsafe fn table_check(&self, core: &FakeCore, used: &RecordMask, out: &mut TableFault) -> u32 {
        core.within(|| self.handle().table_check(cptr(core), used, out))
    }
    unsafe fn on_loaded(&self, core: &FakeCore, rec: usize) {
        core.within(|| self.handle().on_loaded(cptr(core), rec))
    }
    unsafe fn tick(&self, core: &FakeCore, phase: u32) {
        core.within(|| self.handle().tick(cptr(core), phase))
    }
    unsafe fn scratch_bytes(&self, core: &FakeCore, keys: &KeysCopy) -> usize {
        core.within(|| self.handle().scratch_bytes(cptr(core), keys))
    }
    unsafe fn module_begin(
        &self,
        core: &FakeCore,
        rec: usize,
        keys: &KeysCopy,
        scratch: &mut [u8],
    ) {
        core.within(|| self.handle().module_begin(cptr(core), rec, keys, scratch))
    }
    unsafe fn module_commit(&self, core: &FakeCore, rec: usize, c: &ModuleCommitCtx) -> i32 {
        core.within(|| self.handle().module_commit(cptr(core), rec, c))
    }
    unsafe fn settle(&self, core: &FakeCore, s: &SettleCtx) {
        core.within(|| self.handle().settle(cptr(core), s))
    }
    unsafe fn dsp_check_sections(&self, core: &FakeCore, sec: &DspSec, job: &mut Job) -> i32 {
        core.within(|| self.handle().dsp_check_sections(cptr(core), sec, job))
    }
    unsafe fn dsp_check_rows(&self, core: &FakeCore, sec: &DspSec) -> i32 {
        core.within(|| self.handle().dsp_check_rows(cptr(core), sec))
    }
    unsafe fn dsp_check_types(&self, core: &FakeCore, sec: &DspSec) -> i32 {
        core.within(|| self.handle().dsp_check_types(cptr(core), sec))
    }
    unsafe fn dsp_admit(&self, core: &FakeCore, job: &Job) -> i32 {
        core.within(|| self.handle().dsp_admit(cptr(core), job))
    }
    unsafe fn dsp_claim(&self, core: &FakeCore, c: &mut Claim) {
        core.within(|| self.handle().dsp_claim(cptr(core), c))
    }
    unsafe fn dsp_release(&self, core: &FakeCore, rec: usize) {
        core.within(|| self.handle().dsp_release(cptr(core), rec))
    }
    unsafe fn dsp_clear(&self, core: &FakeCore, rec: usize) -> bool {
        core.within(|| self.handle().dsp_clear(cptr(core), rec))
    }
    unsafe fn dsp_row_step(
        &self,
        core: &FakeCore,
        rec: usize,
        want: &mut u32,
        write: bool,
    ) -> Option<RowWrite> {
        core.within(|| self.handle().dsp_row_step(cptr(core), rec, want, write))
    }
}

mod owner_box;
pub use owner_box::OwnerBox;

#[cfg(test)]
mod payload_tests;

/// `Provider::start_in` as the lifecycle runs it: the tables hand out handles to `SERVICE_PACKAGE` for the call. The slot is placed in `core`'s map first, because the service
/// converts the addresses of its own state while it starts; `Provider::stop` of the box ends it (`RowBuilder` releases the placement); a refused start releases it here.
pub fn start_in_as_service<P: Provider<FakeCore>>(
    core: &FakeCore,
    slot: &mut core::mem::MaybeUninit<P>,
) -> Result<(), Status> {
    crate::contract::assert_locked("a service started");
    core.addresses()
        .place(slot.as_mut_ptr() as *mut u8, core::mem::size_of::<P>());
    let started = core.within(|| starting(core, || P::start_in(core, slot)));
    if started.is_err() {
        // a refused start leaves nothing placed: the caller frees the slot
        core.addresses().release(slot.as_mut_ptr() as *mut u8);
    }
    started
}
