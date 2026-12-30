//! Effect rows claimed and published as the loader does it, for the host tests of the fx service: `DspPart::claim` over a job of effect records, and the `row_step` that sets the
//! published byte of a row. The owner (`Fx`) holds the rows, so a test builds its state through these parts and never writes the rows.
#![allow(dead_code)]
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::dsp::{
    Job, FX_FLAGS, FX_PARAMS, FX_PROCESS, FX_REC, FX_STEPS, FX_STEP_ROUTE, L2_BYTE_BASE, L2_SW_BASE,
};
use dkrt_abi::provider::DspPart;
use dkrt_abi::service::Claim;
use dkrt_svc_fx::fx::Fx;

/// The module record that fills the rows below the one a test wants (`claim_row`).
const FILLER: usize = 60;

/// The load address of the claims here.
pub const BASE: u32 = L2_BYTE_BASE + 0x1000;

/// What an effect record of the DSP section says that the row words come from: the process entry, the words p0 to p7 and the flags.
#[derive(Clone, Copy, Default)]
pub struct EffectRecord {
    pub process: u32,
    pub par: [u32; 8],
    pub flags: u32,
}

/// The pc word a row claimed for a record with process entry `process` publishes.
pub fn pc_of(process: u32) -> u32 {
    L2_SW_BASE + (BASE + process - L2_BYTE_BASE) / 2
}

/// Module record `rec` claims one row for each of `records` (the lowest free ones, below the image's limit), as the loader does at the DSP claim of a load.
pub fn claim_records<C: CoreApi>(fx: &mut Fx, core: &C, rec: usize, records: &[EffectRecord]) {
    let mut bytes = std::vec![0u8; FX_REC as usize * records.len()];
    for (i, r) in records.iter().enumerate() {
        let at = FX_REC as usize * i;
        let mut put = |off: u32, v: u32| {
            bytes[at + off as usize..][..4].copy_from_slice(&v.to_be_bytes());
        };
        put(FX_PROCESS, r.process);
        put(FX_FLAGS, r.flags);
        for (k, w) in r.par.iter().enumerate() {
            put(FX_PARAMS + 4 * k as u32, *w);
        }
    }
    let mut job = Job::empty();
    job.fxs = bytes.as_ptr();
    job.nfx = records.len() as u32;
    let mut c = Claim {
        rec,
        job: &job,
        base: BASE,
        byte_shift: 0,
        state_at: 0,
    };
    DspPart::claim(fx, core, &mut c);
}

/// Module record `rec` claims `n` effect rows of zero records.
pub fn claim_rows<C: CoreApi>(fx: &mut Fx, core: &C, rec: usize, n: usize) {
    claim_records(fx, core, rec, &std::vec![EffectRecord::default(); n]);
}

/// Module record `rec` holds effect row `row` and no row below it: the rows below are claimed for another module and given back.
pub fn claim_row<C: CoreApi>(fx: &mut Fx, core: &C, rec: usize, row: usize) {
    claim_rows(fx, core, FILLER, row);
    claim_rows(fx, core, rec, 1);
    DspPart::release(fx, core, FILLER);
}

/// `claim_row` for an effect record with the words `record`.
pub fn claim_row_with<C: CoreApi>(
    fx: &mut Fx,
    core: &C,
    rec: usize,
    row: usize,
    record: EffectRecord,
) {
    claim_rows(fx, core, FILLER, row);
    claim_records(fx, core, rec, &[record]);
    DspPart::release(fx, core, FILLER);
}

/// The words of the `ordinal`-th row of module record `rec` are in the DSP: the loader's write of the route word is accepted and marks the row published.
pub fn publish_row<C: CoreApi>(fx: &mut Fx, core: &C, rec: usize, ordinal: u32) {
    let mut want = ordinal * FX_STEPS + FX_STEP_ROUTE;
    let write = DspPart::row_step(fx, core, rec, &mut want, true).expect("the row is claimed");
    *write.published.expect("the step marks the row") = 1;
}
