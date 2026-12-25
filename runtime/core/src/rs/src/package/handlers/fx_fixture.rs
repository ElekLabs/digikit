//! The fx service as the runtime has it: a service file (`fx.dks`), not a row of the image. A host test of the DSP section, the effect rows or the attribution of
//! an effect needs its row: this adds it to the table as `Registry::add` does at the commit of the loaded file, and takes it out as `Registry::remove` does at the unload.
//! Take the test lock first (`test_lock::LOCK`): the row table is a static.
use crate::package::handlers::{dks_decls, services};
use crate::package::provider_rows::{self, RowSource};
use dkrt_abi::dsp::{Job, FX_PROCESS, FX_REC, FX_STEPS, FX_STEP_ROUTE, L2_BYTE_BASE, L2_SW_BASE};
use dkrt_abi::service::Claim;
use dkrt_sdk::OK;

/// The module record of the service file in these tests.
const FILE_REC: usize = 7;

/// The pc word of a row that `claim_rows` claimed (the entry's process word is `CLAIM_PROCESS`, the load address the start of the DSP's code area).
pub(crate) const CLAIM_PC: u32 = L2_SW_BASE + CLAIM_PROCESS / 2;
const CLAIM_PROCESS: u32 = 0xc000;

/// Back to the start state (all rows free) of the services that hold DSP rows: the machines service's voice rows and the fx service's published describe table. The fx service's rows
/// are its owner's (`LoadedFx::new` makes a new owner, so they start free).
pub(crate) fn reset_rows() {
    crate::package::handlers::machines_fixture::reset_rows();
    // a new owner of the describe table starts it empty: `Fx::new` makes it as the start does
    drop(dkrt_svc_fx::fx::Fx::new());
}

/// Module record `rec` claims `n` effect rows of the loaded fx file, as the loader does at the DSP claim of a load (`ServiceTable::dsp_claim` over a job of `n` effect records).
pub(crate) fn claim_rows(rec: usize, n: usize) {
    let mut records = std::vec![0u8; FX_REC as usize * n];
    for i in 0..n {
        let at = FX_REC as usize * i + FX_PROCESS as usize;
        records[at..at + 4].copy_from_slice(&CLAIM_PROCESS.to_be_bytes());
    }
    let mut job = Job::empty();
    job.fxs = records.as_ptr();
    job.nfx = n as u32;
    let mut claim = Claim {
        rec,
        job: &job,
        base: L2_BYTE_BASE,
        byte_shift: 0,
        state_at: 0,
    };
    // SAFETY: the job lies in this frame; the claim reads its records
    unsafe { services().dsp_claim(&mut claim) };
}

/// Module record `rec` holds effect row `row` and no row below it: the rows below are claimed for another record and given back.
pub(crate) fn claim_row_at(rec: usize, row: usize) {
    const FILLER: usize = 60;
    claim_rows(FILLER, row);
    claim_rows(rec, 1);
    // SAFETY: the loader's release of a record's rows
    unsafe { services().dsp_release(FILLER) };
}

/// The loader's release of the rows of module record `rec`.
pub(crate) fn release_rows(rec: usize) {
    // SAFETY: the loader's release of a record's rows
    unsafe { services().dsp_release(rec) };
}

/// The loader's write of the route word of effect `ordinal` of module record `rec` is accepted: the row counts as published.
pub(crate) fn publish_row(rec: usize, ordinal: u32) {
    let mut want = ordinal * FX_STEPS + FX_STEP_ROUTE;
    // SAFETY: the row step is the loader's call; the byte it marks is the owner's
    let write =
        unsafe { services().dsp_row_step(rec, &mut want, true) }.expect("the row is claimed");
    *write.published.expect("the step marks the row") = 1;
}

/// What the loaded fx file holds of effect row `k` (all free without the file): the module record + 1 that holds it (0: free), whether its words went to the DSP and its pc word.
pub(crate) fn row(k: usize) -> (u8, bool, u32) {
    let owner = dkrt_svc_fx_dks::DK_SVC_OWNER.instance();
    if owner.is_null() {
        // no fx file: no row is held
        return (0, false, 0);
    }
    // SAFETY: the owner is live while `LoadedFx` is
    let fx = unsafe { &*owner };
    (
        fx.effects().row(k).module().map_or(0, |m| m.byte()),
        fx.dsp().published(k),
        fx.dsp().pc(k),
    )
}

/// The builder call `dk_fx_add` of the module whose context is `ctx` (its `init` is open), for the effect of `index` of its header table.
pub(crate) unsafe fn add_fx(ctx: *mut u8, index: u32) {
    dks_decls::fx_add_fx(ctx, index);
}

/// The fx file loaded: its owner is in its cell and its row is in the table, as the loader leaves them after the commit of the loaded file.
pub(crate) struct LoadedFx;

impl LoadedFx {
    pub(crate) fn new() -> LoadedFx {
        // an owner that an earlier case left is not this file's
        dks_decls::fx_stop();
        let instance = dks_decls::fx_start().expect("the owner of the fx file starts");
        let row = RowSource {
            row: dks_decls::fx_row(),
            instance,
            extent: 0..usize::MAX,
        };
        assert_eq!(unsafe { provider_rows::add(FILE_REC, row, None) }, OK);
        LoadedFx
    }
}

impl Drop for LoadedFx {
    fn drop(&mut self) {
        unsafe { provider_rows::remove(FILE_REC) };
        dks_decls::fx_stop();
    }
}
