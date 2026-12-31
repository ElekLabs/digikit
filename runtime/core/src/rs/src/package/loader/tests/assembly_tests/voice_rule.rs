//! The voice rule over the real packed `machines` service and `sine` machine on the Digitone II, whose voices replace a stock one: a voice cost that
//! `16 x cost <= headroom` would refuse loads, and one above the device's ceiling is still refused. The claim of the packed file is rewritten to the
//! cost of each case, as an older module carries its own.
use super::*;
use dkrt_fit::VoiceTerms;

/// Writes `units` as the module's claim on `machines.voice_cost` in its packed bytes (the `USES` item: owner, pool, count).
fn set_voice_cost(bytes: &mut [u8], units: u32) {
    let (owner, pool) = dkheader::POOL_DSP_COST_VOICE;
    let item = [owner.to_be_bytes(), pool.to_be_bytes()].concat();
    let at = bytes
        .windows(item.len())
        .position(|w| w == item)
        .expect("the machine claims its voice cost")
        + item.len();
    bytes[at..at + 4].copy_from_slice(&units.to_be_bytes());
    reseal(bytes);
}

#[test]
fn a_machine_loads_up_to_the_ceiling_with_the_replaced_voice_and_is_refused_above_it() {
    let _g = clean();
    let dev = DN2;
    if !dev.has_firmware() {
        return;
    }
    let image = Image::read(dev, "emulator");
    let terms = VoiceTerms::of_profile(profiles::limits(dev.profile.id));
    let top = terms.ceiling(dev.profile.dsp_voices, dev.profile.dsp_headroom);
    assert!(
        top * dev.profile.dsp_voices > dev.profile.dsp_headroom,
        "without the credit this voice cost is refused"
    );
    let short = Verdict::Refused(Reason::Short(name_hash("core"), name_hash("dsp_cost")));
    for (units, want) in [(top, Verdict::Accepted), (top + 1, short)] {
        unsafe {
            let (mut l, plan) = planned_with(dev, &image, &[&SINE], &SERVICES, &|_, bytes| {
                set_voice_cost(bytes, units)
            });
            let _dsp = dsp_env(dev, &l, &plan);
            // the capacity check is the admission's verdict: a module with a DSP section does not go further on the host
            let run = boot_run(&mut l, &plan, &[&SINE], true);
            assert_eq!(run.verdict(0), want, "a voice of {units} instructions");
        }
        let _ = clean_state();
    }
}
