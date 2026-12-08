//! A live load of a machine whose DSP voices belong to a service that is not up (the machines service, which the boot did not need): the file check cannot ask the owner to take the
//! voices, so it must not refuse the file for it. The load brings the service up, and its place step checks the section again with the service up (on the device the
//! machines service started by the live load of a shipped machine; the host's place step does not model the service's rows, so only the check is asserted here).
use super::*;
use crate::package::refusal_detail::RefusalDetail;

#[test]
fn a_machine_whose_voice_owner_is_down_but_on_the_card_passes_the_live_check() {
    let _g = clean();
    for dev in DEVICES.iter().copied().filter(Dev::has_firmware) {
        let image = Image::read(dev, "emulator");
        unsafe {
            let (mut l, plan) = planned(dev, &image, &[&LFO_SHAPE, &SINE], &SERVICES);
            let _dsp = dsp_env(dev, &l, &plan);
            // both are on the card and in the plan; the boot starts the first only
            let rec = boot_record(&[LFO_SHAPE.leaf]);
            let mut rt = Box::new(crate::package::lifecycle::Rt::new(&mut l as *mut _));
            rt.boot(&dkrt_abi::boot_paths::BootPaths::of_head(&rec));
            assert_eq!(crate::boot::rows().results[0], OK, "{}", dev.name);
            crate::package::boot_idx::set(u32::MAX);
            l.phase = Phase::Closed;
            assert_eq!(
                l.live_check_load(1, b"modules/sine.dkm\0".as_ptr()),
                OK,
                "{}",
                dev.name
            );
            assert_eq!(l.take_refusal(), RefusalDetail::NONE, "{}", dev.name);
        }
        let _ = clean_state();
    }
}
