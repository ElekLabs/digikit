//! The hooks of the file. A relay hook is a plain Rust `extern "C"` function: the relay stub calls it as `fn(frame, arg) -> action` (docs/plans/site-relay.md), so no assembler entry is needed.
use crate::device_profile::PROFILE;
use crate::firmware::passes::FirmwarePasses;
use crate::firmware::pattern::FirmwarePattern;
use crate::firmware::transport::FirmwareTransport;
use dkrt_svc_rt::{Action, ImportCore, SiteFrame};
use dkrt_svc_sequencer::{LedWrite, PassCounters, TrigBuild, TrigLed, TrigLook, TrigPipeline};

/// The trig keys' LED values on the device of this file.
const LOOK: TrigLook = TrigLook::of(PROFILE.id);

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

/// The shared LED write of the grid's step loop (`cf.sequencer.hook.grid_trig_led`, UI task, finding 205): a plain trig (layer 2, or layer 3 when its trig bit is set) the track's step mask rests in the pass playing now gets the device's look
/// in the value the loop pushed for the LED setter; every other write goes on as it was. The answer is always `Continue`: the displaced `push, push, jsr` of the tail make the call.
///
/// # Safety
/// `frame` is the frame of a live relay call at the step loop's write (the loop's layer and value are the first two words of the site's stack).
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub unsafe extern "C" fn grid_trig_led(frame: *mut u32, _arg: u32) -> u32 {
    let mut view = SiteFrame::from_raw(frame);
    let write = LedWrite::from_frame(&view);
    if let Some(value) = TrigLed::recolour::<_, FirmwarePasses, FirmwareTransport, FirmwarePattern>(
        &ImportCore,
        &write,
        LOOK,
    ) {
        LedWrite::put(frame, value);
    }
    view.finish(Action::Continue)
}
