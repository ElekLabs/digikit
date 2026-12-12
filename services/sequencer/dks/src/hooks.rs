//! The hook of the file. A relay hook is a plain Rust `extern "C"` function: the relay stub calls it as `fn(frame, arg) -> action` (docs/plans/site-relay.md), so no assembler entry is needed.
use crate::passes::FirmwarePasses;
use dkrt_svc_rt::{ImportCore, SiteFrame};
use dkrt_svc_sequencer::{PassCounters, TrigBuild, TrigPipeline};

/// The call of the audio-track trig builder in the per-tick interrupt (`cf.sequencer.hook.isr_build_trig_call`): the call decoded from the frame, the pipeline's verdict, the action word.
///
/// The packer resolves a hook's `entry` by symbol, so the function is `no_mangle` on the ColdFire (as the key routine of the shortcuts service).
///
/// # Safety
/// `frame` is the frame of a live relay call at the handler's call of the builder.
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub unsafe extern "C" fn isr_build_trig_call(frame: *mut u32, _arg: u32) -> u32 {
    let mut frame = SiteFrame::from_raw(frame);
    let trig = TrigBuild::from_frame(&frame);
    let trig = trig.at_pass(FirmwarePasses::pass(trig.track()));
    frame.finish(TrigPipeline::run(&ImportCore, &trig).action())
}
