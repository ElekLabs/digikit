//! The machines service as the host tests of the core see it: its voice rows are its owner's (`Voices`), not the loader's state. A host test claims and publishes rows
//! through the loader's own calls, as a DSP load does, and reads them here (the core names no service crate outside `handlers`). Take the test lock first
//! (`test_lock::LOCK`): the file's owner is a static.
//!
//! The one state a test writes itself is a MISSING placeholder (`seed_placeholder`): the service parks one for a run-time machine type, and the host fixture's device id
//! (0) has no profile, so it has no such type.
use crate::package::handlers::{dks_decls, services};
use dkrt_abi::dsp::{
    Job, L2_BYTE_BASE, MAX_ROWS, PLACEHOLDER_OWNER, ROW_STEPS, VOICE_ENTRY, VOICE_LATCH, VOICE_V3,
};
use dkrt_abi::service::Claim;
use dkrt_svc_machines::voices::voice_rows::RowsImage;
use dkrt_svc_machines_dks::DK_SVC_OWNER;

/// The voice entry's code address: with the load address at the start of the DSP's code area the row's pc is the one of an effect row (`fx_fixture::CLAIM_PC`).
const CLAIM_ENTRY: u32 = 0xc000;

/// Module record `rec` claims `n` voice rows with the latch mask `latched`, as the loader does at the DSP claim of a load. The rows' machine type is 0 (no profile).
pub(crate) fn claim_voice_rows(rec: usize, n: usize, latched: u32) {
    dks_decls::machines_start();
    let mut records = std::vec![0u8; VOICE_V3 as usize * n];
    for i in 0..n {
        let mut put = |at: u32, v: u32| {
            records[VOICE_V3 as usize * i + at as usize..][..4].copy_from_slice(&v.to_be_bytes())
        };
        put(VOICE_ENTRY, CLAIM_ENTRY);
        put(VOICE_LATCH, latched);
    }
    let mut job = Job::empty();
    job.voices = records.as_ptr();
    job.nvoice = n as u32;
    job.vstride = VOICE_V3;
    let mut claim = Claim {
        rec,
        job: &job,
        base: L2_BYTE_BASE,
        byte_shift: 0,
        state_at: 0,
    };
    // SAFETY: the job lies in this frame; the claim reads its records
    unsafe { services().dsp_claim(&mut claim) };
    let held = vrows()
        .row_owner
        .iter()
        .filter(|o| **o == rec as u8 + 1)
        .count();
    assert_eq!(held, n, "the machines service claimed the rows");
}

/// The loader's write of the type word of voice row `ordinal` of module record `rec` is accepted: the row counts as published.
pub(crate) fn publish_voice_row(rec: usize, ordinal: u32) {
    let mut want = ordinal * ROW_STEPS + ROW_STEPS - 1;
    // SAFETY: the row step is the loader's call; the byte it marks is the owner's
    let write =
        unsafe { services().dsp_row_step(rec, &mut want, true) }.expect("the row is claimed");
    *write.published.expect("the step marks the row") = 1;
}

/// The loader's release of the voice rows of module record `rec` (every service's release, as the loader makes it).
pub(crate) fn release_voice_rows(rec: usize) {
    // SAFETY: the loader's release of a record's rows
    unsafe { services().dsp_release(rec) };
}

/// A copy of the voice rows of the started owner. Panics when there is none: a fresh owner's free rows would prove nothing about the one that stopped.
pub(crate) fn vrows() -> RowsImage {
    DK_SVC_OWNER
        .with(|m| m.voices().rows().image())
        .expect("the machines owner is started and idle")
}

/// Make voice row `k` a MISSING placeholder of machine type `t`.
pub(crate) fn seed_placeholder(k: usize, t: u32) {
    assert!(k < MAX_ROWS);
    dks_decls::machines_start();
    DK_SVC_OWNER
        .with(|m| {
            let rows = m.voices_mut().rows_mut();
            let mut image = rows.image();
            image.row_owner[k] = PLACEHOLDER_OWNER;
            image.row_type[k] = t;
            rows.load(image);
        })
        .expect("the machines owner is idle");
}

/// Every voice row free again, when the file has an owner (a new one starts so).
pub(crate) fn reset_rows() {
    if !DK_SVC_OWNER.instance().is_null() {
        DK_SVC_OWNER
            .with(|m| *m.voices_mut() = dkrt_svc_machines::voices::Voices::new())
            .expect("the machines owner is idle");
    }
    dkrt_svc_machines::published::reset();
    dkrt_svc_machines::voices::voice_faults::reset();
    dkrt_svc_machines::controls::key_capture::reset();
}

/// The builder call `dk_machine_add` of the module whose context is `ctx` (its `init` is open), for the machine of `index` of its header table.
pub(crate) unsafe fn add_machine(ctx: *mut u8, index: u32) {
    dks_decls::machines_add_machine(ctx, index);
}
