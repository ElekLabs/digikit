use super::row::{check, CheckedRow, PartLookup};
use super::tables::*;
use super::{callback_status, Step};
use super::{
    ProviderRow, Status, PART_COMMAND, PART_DESCRIBE, PART_DEVICE_KNOBS, PART_DSP, PART_LEAVE,
    PART_LET_GO, PART_LIFECYCLE, PART_PARAMETERS, PART_PAYLOADS, PART_PROCESSOR, PART_QUERY,
    PART_RECORDS, PART_STATE, PART_TICK,
};
use crate::dsp::{DspSec, Job};
use crate::keys::KeysCopy;
use crate::parameter::{ParameterInfo, ParameterPlace, ParameterRange, RowCode, Track};
use crate::record_mask::RecordMask;
use crate::service::{ApplyCtx, CheckCtx, Claim, ModuleCommitCtx, RowWrite, SettleCtx, TableFault};
use core::ffi::c_void;
use core::mem::{align_of, size_of};
use core::ops::Range;
use dkrt_sdk::fault::DIAG_WORDS;
use dkrt_sdk::{E_FORMAT, E_MISSING, E_NO_DSP, E_SVC_ABI, OK};

/// A service row the core read from a file, resolved against the part versions it knows, with the instance its functions work on: what the core keeps for one loaded
/// provider and calls through. A part the service did not adopt answers with its default (accept, nothing). The pointers stay valid from link until the package is freed: the owner of the handle drops it first.
#[derive(Clone, Copy)]
pub struct ProviderHandle {
    name: u32,
    instance: *mut c_void,
    lifecycle: *const LifecycleV1,
    /// The records part: the table of version 1 or of version 2 (whichever the service adopted; at most one is non-null).
    records: *const RecordsV1,
    records2: *const RecordsV2,
    dsp: *const DspV1,
    processor: *const ProcessorV1,
    tick: *const TickV1,
    query: *const QueryV1,
    command: *const CommandV1,
    describe: *const DescribeV1,
    state: *const StateV1,
    payloads: *const PayloadsV1,
    parameters: *const ParameterStoreV1,
    /// The knob store part: the table of version 1, or the first part of one of version 2.
    device_knobs: *const DeviceKnobStoreV1,
    /// `DeviceKnobStore::code`, which a part of version 2 has.
    device_knob_code: Option<DeviceKnobCode>,
    leave: *const LeaveV1,
    let_go: *const LetGoV1,
}

/// The table of a part that is inside `extent` and aligned, or the refusal.
fn table_of<T>(found: PartLookup, extent: &Range<usize>) -> Result<*const T, Status> {
    match found {
        PartLookup::Missing => Ok(core::ptr::null()),
        PartLookup::TooNew { .. } => Err(E_SVC_ABI),
        PartLookup::Found { table, .. } => {
            let at = table as usize;
            let end = at.checked_add(size_of::<T>());
            if at % align_of::<T>() != 0 || at < extent.start || end.is_none_or(|e| e > extent.end)
            {
                return Err(E_FORMAT);
            }
            Ok(table as *const T)
        }
    }
}

impl ProviderHandle {
    /// The handle of no service: the filler of the unused cells of a row table. Nothing walks it (a walk covers the filled prefix), and a call through it would fault.
    pub const EMPTY: ProviderHandle = ProviderHandle {
        name: 0,
        instance: core::ptr::null_mut(),
        lifecycle: core::ptr::null(),
        records: core::ptr::null(),
        records2: core::ptr::null(),
        dsp: core::ptr::null(),
        processor: core::ptr::null(),
        tick: core::ptr::null(),
        query: core::ptr::null(),
        command: core::ptr::null(),
        describe: core::ptr::null(),
        state: core::ptr::null(),
        payloads: core::ptr::null(),
        parameters: core::ptr::null(),
        device_knobs: core::ptr::null(),
        device_knob_code: None,
        leave: core::ptr::null(),
        let_go: core::ptr::null(),
    };

    /// Resolve `row` (read from a package that lies in `extent`) for `instance`. `E_FORMAT` for a row, a table or a record kinds array outside `extent` or a null instance, `E_SVC_ABI` for a
    /// part whose version is newer than this core knows.
    ///
    /// # Safety
    /// As [`check`]: `extent` is readable; the handle is dropped before the package is freed. `instance` is what the row's functions work on.
    pub unsafe fn resolve(
        row: &ProviderRow,
        extent: Range<usize>,
        instance: *mut c_void,
    ) -> Result<ProviderHandle, Status> {
        if instance.is_null() {
            return Err(E_FORMAT);
        }
        let row: CheckedRow<'_> = check(row, extent.clone())?;
        let lifecycle =
            table_of::<LifecycleV1>(row.part(PART_LIFECYCLE, LIFECYCLE_NEWEST), &extent)?;
        let (records, records2) = match row.part(PART_RECORDS, RECORDS_NEWEST) {
            PartLookup::Found { table, version: 1 } => (
                table_of::<RecordsV1>(PartLookup::Found { table, version: 1 }, &extent)?,
                core::ptr::null(),
            ),
            found => (core::ptr::null(), table_of::<RecordsV2>(found, &extent)?),
        };
        let (device_knobs, device_knob_code) =
            match row.part(PART_DEVICE_KNOBS, DEVICE_KNOBS_NEWEST) {
                found @ PartLookup::Found { version: 2, .. } => {
                    let table = table_of::<DeviceKnobStoreV2>(found, &extent)?;
                    // SAFETY: `table_of` checked that the table lies inside `extent`
                    let code = unsafe { table.as_ref() }.map(|t| t.code);
                    (table.cast::<DeviceKnobStoreV1>(), code)
                }
                found => (table_of(found, &extent)?, None),
            };
        // SAFETY: `table_of` checked that the table lies inside `extent`, which the caller guarantees readable.
        let (kinds, n) = unsafe {
            match (records.as_ref(), records2.as_ref()) {
                (Some(r), _) => (r.kinds, r.nkinds as usize),
                (_, Some(r)) => (r.kinds, r.nkinds as usize),
                _ => (core::ptr::null(), 0),
            }
        };
        if n != 0 {
            let at = kinds as usize;
            let len = n.checked_mul(size_of::<(u32, u32)>());
            let end = len.and_then(|l| at.checked_add(l));
            if kinds.is_null()
                || at % align_of::<(u32, u32)>() != 0
                || at < extent.start
                || end.is_none_or(|e| e > extent.end)
            {
                return Err(E_FORMAT);
            }
        }
        Ok(ProviderHandle {
            name: row.name(),
            instance,
            lifecycle,
            records,
            records2,
            dsp: table_of(row.part(PART_DSP, DSP_NEWEST), &extent)?,
            processor: table_of(row.part(PART_PROCESSOR, PROCESSOR_NEWEST), &extent)?,
            tick: table_of(row.part(PART_TICK, TICK_NEWEST), &extent)?,
            query: table_of(row.part(PART_QUERY, QUERY_NEWEST), &extent)?,
            command: table_of(row.part(PART_COMMAND, COMMAND_NEWEST), &extent)?,
            describe: table_of(row.part(PART_DESCRIBE, DESCRIBE_NEWEST), &extent)?,
            state: table_of(row.part(PART_STATE, STATE_NEWEST), &extent)?,
            payloads: table_of(row.part(PART_PAYLOADS, PAYLOADS_NEWEST), &extent)?,
            parameters: table_of(row.part(PART_PARAMETERS, PARAMETERS_NEWEST), &extent)?,
            device_knobs,
            device_knob_code,
            leave: table_of(row.part(PART_LEAVE, LEAVE_NEWEST), &extent)?,
            let_go: table_of(row.part(PART_LET_GO, LET_GO_NEWEST), &extent)?,
        })
    }

    pub unsafe fn processor_kind(&self) -> Option<u32> {
        self.processor.as_ref().map(|p| p.kind)
    }

    pub unsafe fn check_processor(&self, core: *const c_void, bytes: u32) -> i32 {
        self.processor
            .as_ref()
            .map_or(E_NO_DSP, |part| (part.check)(self.instance, core, bytes))
    }

    pub unsafe fn stage_processor(
        &self,
        core: *const c_void,
        owner: u8,
        key: u32,
        bytes: &[u8],
    ) -> i32 {
        let Some(part) = self.processor.as_ref() else {
            return E_NO_DSP;
        };
        let Ok(len) = u32::try_from(bytes.len()) else {
            return E_FORMAT;
        };
        (part.stage)(self.instance, core, owner, key, bytes.as_ptr(), len)
    }

    pub unsafe fn activate_processor(&self, core: *const c_void, owner: u8) -> i32 {
        self.processor
            .as_ref()
            .map_or(E_NO_DSP, |part| (part.activate)(self.instance, core, owner))
    }

    pub unsafe fn retire_processor(&self, core: *const c_void, owner: u8) -> i32 {
        self.processor
            .as_ref()
            .map_or(E_NO_DSP, |part| (part.retire)(self.instance, core, owner))
    }

    /// The name hash of the service.
    pub fn name(&self) -> u32 {
        self.name
    }

    /// The instance the functions work on.
    pub fn instance(&self) -> *mut c_void {
        self.instance
    }

    /// The record kinds the service owns: (kind, whole record length, with `KIND_GENERIC` set for a generic kind). None without a records part.
    ///
    /// # Safety
    /// The handle's tables are valid.
    pub unsafe fn kinds(&self) -> &'static [(u32, u32)] {
        match (self.records.as_ref(), self.records2.as_ref()) {
            (Some(r), _) => r.kinds(),
            (_, Some(r)) => core::slice::from_raw_parts(r.kinds, r.nkinds as usize),
            _ => &[],
        }
    }

    // ---- the lifecycle part

    /// `Provider::attach`: the consumer's section (`c.reg`, null for none) and image base.
    pub unsafe fn attach(&self, core: *const c_void, c: &ApplyCtx) -> i32 {
        ((*self.lifecycle).attach)(self.instance, core, c)
    }
    /// `Provider::detach` for owner id `owner`.
    pub unsafe fn detach(&self, core: *const c_void, owner: u8) {
        ((*self.lifecycle).detach)(self.instance, core, owner)
    }
    /// `Provider::can_stop`.
    pub unsafe fn can_stop(&self, core: *const c_void) -> i32 {
        ((*self.lifecycle).can_stop)(self.instance, core)
    }
    /// `Provider::can_detach`; `can_stop` for a service with no leave part.
    ///
    /// # Safety
    /// `core` is the core the service was started with, and the call is made on its task.
    pub unsafe fn can_detach(&self, core: *const c_void) -> i32 {
        match self.leave.as_ref() {
            Some(t) => (t.can_detach)(self.instance, core),
            None => self.can_stop(core),
        }
    }
    /// `Provider::let_go`; `Done` for a service with no such part.
    ///
    /// # Safety
    /// `core` is the core the service was started with, and the call is made on its task.
    pub unsafe fn let_go(&self, core: *const c_void) -> Step {
        match self.let_go.as_ref() {
            Some(t) if (t.let_go)(self.instance, core) != OK => Step::Pending,
            _ => Step::Done,
        }
    }
    /// `Provider::can_leave`; `false` for a service with no leave part.
    ///
    /// # Safety
    /// `core` is the core the service was started with, and the call is made on its task.
    pub unsafe fn can_leave(&self, core: *const c_void) -> bool {
        self.leave
            .as_ref()
            .is_some_and(|t| (t.can_leave)(self.instance, core) != 0)
    }
    pub unsafe fn settle(&self, core: *const c_void, s: &SettleCtx) {
        ((*self.lifecycle).settle)(self.instance, core, s)
    }
    pub unsafe fn reload_done(&self, core: *const c_void) {
        ((*self.lifecycle).reload_done)(self.instance, core)
    }

    // ---- the records part

    /// The bytes of load scratch the module with header table `keys` needs (`Records::scratch_bytes`); 0 for a version 1 table or none.
    pub unsafe fn scratch_bytes(&self, core: *const c_void, keys: &KeysCopy) -> usize {
        match self.records2.as_ref() {
            Some(r) => (r.scratch_bytes)(self.instance, core, keys),
            None => 0,
        }
    }
    /// `Records::begin` for module record `rec` with the load's scratch block (a version 1 table gets none).
    pub unsafe fn module_begin(
        &self,
        core: *const c_void,
        rec: usize,
        keys: &KeysCopy,
        scratch: &mut [u8],
    ) {
        if let Some(r) = self.records2.as_ref() {
            (r.begin)(
                self.instance,
                core,
                rec,
                keys,
                scratch.as_mut_ptr(),
                scratch.len(),
            )
        } else if let Some(r) = self.records.as_ref() {
            (r.begin)(self.instance, core, rec)
        }
    }
    pub unsafe fn module_commit(
        &self,
        core: *const c_void,
        rec: usize,
        c: &ModuleCommitCtx,
    ) -> i32 {
        match (self.records.as_ref(), self.records2.as_ref()) {
            (Some(r), _) => (r.commit)(self.instance, core, rec, c),
            (_, Some(r)) => (r.commit)(self.instance, core, rec, c),
            _ => OK,
        }
    }
    pub unsafe fn check(&self, core: *const c_void, step: u32, c: &CheckCtx) -> i32 {
        match (self.records.as_ref(), self.records2.as_ref()) {
            (Some(r), _) => (r.check)(self.instance, core, step, c),
            (_, Some(r)) => (r.check)(self.instance, core, step, c),
            _ => OK,
        }
    }
    /// One record of the consumer's section: a kind the service does not own is `OK` and not passed on.
    pub unsafe fn apply_record(
        &self,
        core: *const c_void,
        kind: u32,
        body: *const u8,
        c: &ApplyCtx,
    ) -> i32 {
        let apply = match (self.records.as_ref(), self.records2.as_ref()) {
            (Some(r), _) => r.apply,
            (_, Some(r)) => r.apply,
            _ => return OK,
        };
        match self.kinds().iter().find(|k| k.0 == kind) {
            Some(&(_, len)) => {
                let len = len & !dkrt_sdk::records::KIND_FLAGS;
                apply(self.instance, core, kind, body, len.saturating_sub(8), c)
            }
            None => OK,
        }
    }

    // ---- the DSP part

    pub unsafe fn dsp_check_sections(
        &self,
        core: *const c_void,
        sec: &DspSec,
        job: &mut Job,
    ) -> i32 {
        match self.dsp.as_ref() {
            Some(d) => (d.check_sections)(self.instance, core, sec, job),
            None => OK,
        }
    }
    pub unsafe fn dsp_check_rows(&self, core: *const c_void, sec: &DspSec) -> i32 {
        match self.dsp.as_ref() {
            Some(d) => (d.check_rows)(self.instance, core, sec),
            None => OK,
        }
    }
    pub unsafe fn dsp_check_types(&self, core: *const c_void, sec: &DspSec) -> i32 {
        match self.dsp.as_ref() {
            Some(d) => (d.check_types)(self.instance, core, sec),
            None => OK,
        }
    }
    pub unsafe fn dsp_admit(&self, core: *const c_void, job: &Job) -> i32 {
        match self.dsp.as_ref() {
            Some(d) => (d.admit)(self.instance, core, job),
            None => OK,
        }
    }
    pub unsafe fn dsp_claim(&self, core: *const c_void, c: &mut Claim) {
        if let Some(d) = self.dsp.as_ref() {
            (d.claim)(self.instance, core, c)
        }
    }
    pub unsafe fn dsp_release(&self, core: *const c_void, rec: usize) {
        if let Some(d) = self.dsp.as_ref() {
            (d.release)(self.instance, core, rec)
        }
    }
    pub unsafe fn dsp_clear(&self, core: *const c_void, rec: usize) -> bool {
        match self.dsp.as_ref() {
            Some(d) => (d.clear)(self.instance, core, rec),
            None => true,
        }
    }
    pub unsafe fn dsp_row_step(
        &self,
        core: *const c_void,
        rec: usize,
        want: &mut u32,
        write: bool,
    ) -> Option<RowWrite> {
        let d = self.dsp.as_ref()?;
        let mut w = RowWrite {
            win: 0,
            word: 0,
            value: 0,
            published: None,
            last: false,
            has_undo: false,
            undo: 0,
        };
        (d.row_step)(self.instance, core, rec, want, write, &mut w).then_some(w)
    }
    pub unsafe fn on_loaded(&self, core: *const c_void, rec: usize) {
        if let Some(d) = self.dsp.as_ref() {
            (d.loaded)(self.instance, core, rec)
        }
    }
    pub unsafe fn attribute(&self, core: *const c_void, site: u32, id: u32) -> Option<usize> {
        let d = self.dsp.as_ref()?;
        let mut m = 0usize;
        (d.attribute)(self.instance, core, site, id, &mut m).then_some(m)
    }
    pub unsafe fn diag(&self, core: *const c_void, words: &[u32; DIAG_WORDS]) {
        if let Some(d) = self.dsp.as_ref() {
            (d.diag)(self.instance, core, words.as_ptr())
        }
    }

    // ---- the tick part

    pub unsafe fn tick(&self, core: *const c_void, phase: u32) {
        if let Some(t) = self.tick.as_ref() {
            (t.tick)(self.instance, core, phase)
        }
    }

    // ---- the query part

    /// The resident query entry's call (`ResidentQueryV1`): `E_NOT_FOUND`-like refusal is the service's; without a query part `E_MISSING`.
    pub unsafe fn query(&self, core: *const c_void, op: u32, req: &[u8], reply: &mut [u8]) -> i32 {
        match self.query.as_ref() {
            Some(q) => (q.query)(
                self.instance,
                core,
                op,
                req.as_ptr(),
                req.len() as u32,
                reply.as_mut_ptr(),
                reply.len() as u32,
            ),
            None => dkrt_sdk::E_MISSING,
        }
    }

    // ---- the command part

    /// The command part's call: the length of the reply or a negative status; without the part `E_MISSING`, the one answer that is the loader's. A service's own `E_MISSING` is an item that is missing
    /// (`callback_status`), so `E_MISSING` from here always says the part is absent.
    ///
    /// # Safety
    ///
    /// The core and the row tables must be live for the call, as for every part call.
    pub unsafe fn command(
        &self,
        core: *const c_void,
        op: u32,
        req: &[u8],
        reply: &mut [u8],
    ) -> i32 {
        match self.command.as_ref() {
            Some(c) => callback_status((c.command)(
                self.instance,
                core,
                op,
                req.as_ptr(),
                req.len() as u32,
                reply.as_mut_ptr(),
                reply.len() as u32,
            )),
            None => dkrt_sdk::E_MISSING,
        }
    }

    // ---- the describe part

    pub unsafe fn table_check(
        &self,
        core: *const c_void,
        used: &RecordMask,
        out: &mut TableFault,
    ) -> u32 {
        match self.describe.as_ref() {
            Some(d) => (d.table_check)(self.instance, core, used, out),
            None => 0,
        }
    }
    /// Does the service adopt the describe part?
    pub fn has_describe(&self) -> bool {
        !self.describe.is_null()
    }
    /// The words the service holds for consumer `owner`, into `out`: the count written. Runs in the caller's task, never inside the owner.
    pub unsafe fn describe(&self, core: *const c_void, owner: u8, out: &mut [u32]) -> usize {
        match self.describe.as_ref() {
            Some(d) => (d.describe)(core, owner, out.as_mut_ptr(), out.len() as u32) as usize,
            None => 0,
        }
    }

    // ---- the payloads part

    /// Does the service adopt the payloads part?
    pub fn has_payloads(&self) -> bool {
        !self.payloads.is_null()
    }
    /// `Payloads::check` of one payload: `OK` when accepted. A service without the part accepts nothing (`E_MISSING`): the core checks `has_payloads` first, so this is never a silent
    /// accept of a body nobody can install.
    pub unsafe fn payload_check(
        &self,
        core: *const c_void,
        kind: u16,
        body: &[u8],
        consumer: u8,
    ) -> i32 {
        match self.payloads.as_ref() {
            Some(t) => (t.check)(
                self.instance,
                core,
                kind as u32,
                body.as_ptr(),
                body.len() as u32,
                consumer,
            ),
            None => dkrt_sdk::E_MISSING,
        }
    }
    /// `Payloads::install`: `body` is `Some` on the first call for a payload only. The step, or the service's refusal.
    pub unsafe fn payload_install(
        &self,
        core: *const c_void,
        kind: u16,
        body: Option<&[u8]>,
        consumer: u8,
    ) -> Result<Step, Status> {
        let Some(t) = self.payloads.as_ref() else {
            return Err(dkrt_sdk::E_MISSING);
        };
        let (at, len) = match body {
            Some(b) => (b.as_ptr(), b.len() as u32),
            None => (core::ptr::null(), 0),
        };
        Step::of_code((t.install)(
            self.instance,
            core,
            kind as u32,
            at,
            len,
            body.is_some(),
            consumer,
        ))
    }
    /// `Payloads::retire` for `who` (a consumer's owner id, or the service's own). `Done` without the part: nothing was installed.
    pub unsafe fn payload_retire(&self, core: *const c_void, who: u8) -> Step {
        match self.payloads.as_ref() {
            // a refusal of retire is not a status the walk can act on: it asks again, as for a busy owner
            Some(t) => Step::of_code((t.retire)(self.instance, core, who)).unwrap_or(Step::Pending),
            None => Step::Done,
        }
    }

    // ---- the parameter store part

    /// Does the service own parameters?
    pub fn has_parameters(&self) -> bool {
        !self.parameters.is_null()
    }
    /// `ParameterStore::row_code`; `E_MISSING` without the part.
    ///
    /// # Safety
    /// The handle's tables and instance are those of a loaded service. `core` is the core its functions take.
    #[inline]
    pub unsafe fn parameter_row_code(
        &self,
        core: *const c_void,
        at: &ParameterPlace,
        track: Option<Track>,
        range: &mut ParameterRange,
    ) -> Result<RowCode, Status> {
        let t = self.parameters.as_ref().ok_or(E_MISSING)?;
        let track = track.map_or(u32::MAX, |t| t.0);
        let mut code = 0;
        match (t.row_code)(self.instance, core, at, track, range, &mut code) {
            OK => Ok(RowCode(code)),
            status => Err(status),
        }
    }

    // ---- the knob store part

    /// Does the service own knobs of the device?
    pub fn has_device_knobs(&self) -> bool {
        !self.device_knobs.is_null()
    }

    /// `DeviceKnobStore::next`; `E_MISSING` without the part.
    ///
    /// # Safety
    /// As `parameter_row_code`.
    #[inline]
    pub unsafe fn device_knob_next(
        &self,
        core: *const c_void,
        after: Option<u32>,
    ) -> Result<u32, Status> {
        let t = self.device_knobs.as_ref().ok_or(E_MISSING)?;
        let mut item = 0;
        match (t.next)(self.instance, core, after.unwrap_or(u32::MAX), &mut item) {
            OK => Ok(item),
            status => Err(status),
        }
    }

    /// `DeviceKnobStore::knob`; `E_MISSING` without the part.
    ///
    /// # Safety
    /// As `parameter_row_code`.
    #[inline]
    pub unsafe fn device_knob(
        &self,
        core: *const c_void,
        item: u32,
        track: Option<Track>,
        info: &mut ParameterInfo,
    ) -> Result<RowCode, Status> {
        let t = self.device_knobs.as_ref().ok_or(E_MISSING)?;
        let track = track.map_or(u32::MAX, |t| t.0);
        let mut code = 0;
        match (t.knob)(self.instance, core, item, track, info, &mut code) {
            OK => Ok(RowCode(code)),
            status => Err(status),
        }
    }

    /// `DeviceKnobStore::code`. A service with a part of version 1 has no such call: its `knob` is asked, and the facts it gives are dropped.
    ///
    /// # Safety
    /// As `parameter_row_code`.
    pub unsafe fn device_knob_code(
        &self,
        core: *const c_void,
        item: u32,
        track: Option<Track>,
    ) -> Result<RowCode, Status> {
        let Some(call) = self.device_knob_code else {
            let mut unused = ParameterInfo::EMPTY;
            return self.device_knob(core, item, track, &mut unused);
        };
        let track = track.map_or(u32::MAX, |t| t.0);
        let mut code = 0;
        match call(self.instance, core, item, track, &mut code) {
            OK => Ok(RowCode(code)),
            status => Err(status),
        }
    }

    // ---- the state part

    /// The `(version, accepts_from)` of the state part; None without it.
    pub fn state_versions(&self) -> Option<(u16, u16)> {
        // SAFETY: a non-null table was checked inside the package by `resolve`.
        unsafe { self.state.as_ref() }.map(|t| (t.version, t.accepts_from))
    }
    /// Can this copy take bytes of `old` layout: `accepts_from <= old <= version`. False without the part.
    pub fn state_accepts(&self, old: u16) -> bool {
        self.state_versions()
            .is_some_and(|(version, from)| from <= old && old <= version)
    }
    /// The most bytes `state_export` writes: 0 without the part (or when the owner is busy).
    pub unsafe fn state_export_max(&self, core: *const c_void) -> usize {
        match self.state.as_ref() {
            Some(t) => (t.export_max)(self.instance, core) as usize,
            None => 0,
        }
    }
    /// Export into `out`: the count written (at most `out.len()`); 0 without the part.
    pub unsafe fn state_export(&self, core: *const c_void, out: &mut [u8]) -> usize {
        match self.state.as_ref() {
            Some(t) => ((t.export)(self.instance, core, out.as_mut_ptr(), out.len() as u32)
                as usize)
                .min(out.len()),
            None => 0,
        }
    }
    /// Import into this copy. `from` is the old copy's `(version, bytes)`; it reaches the service only when `state_accepts(version)`, else the service gets `None`.
    /// OK without the part.
    pub unsafe fn state_import(&self, core: *const c_void, from: Option<(u16, &[u8])>) -> i32 {
        let Some(t) = self.state.as_ref() else {
            return OK;
        };
        match from.filter(|(v, _)| self.state_accepts(*v)) {
            Some((_, b)) => (t.import)(self.instance, core, b.as_ptr(), b.len() as u32, true),
            None => (t.import)(self.instance, core, core::ptr::null(), 0, false),
        }
    }
}

#[cfg(test)]
mod tests;
