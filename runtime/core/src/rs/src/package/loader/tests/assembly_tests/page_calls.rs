//! A page callback that faults, over a real packed module loaded through the boot: the core's call runs it as that module, and a fault at an address of the module's loaded code
//! is put down to it, as module code running a callback. No ColdFire code runs, so a module registers no page on the host: a host function stands for the draw callback and takes
//! the fault.
use super::*;
use crate::fault::tests::fault_record_at;
use crate::module_entries::ModuleEntries;
use crate::package::core_api::{CoreApi, REAL_CORE};
use core::sync::atomic::{AtomicU32, Ordering::SeqCst};

/// The address the callback faults at, and what the record said: module index, phase, the first word of the module's name.
static PC: AtomicU32 = AtomicU32::new(0);
static SEEN: [AtomicU32; 3] = [
    AtomicU32::new(u32::MAX),
    AtomicU32::new(u32::MAX),
    AtomicU32::new(u32::MAX),
];

unsafe extern "C" fn faulting_draw(_canvas: *const u8, _state: *const u8) {
    let (module, phase, name) = fault_record_at(PC.load(SeqCst));
    SEEN[0].store(module, SeqCst);
    SEEN[1].store(phase, SeqCst);
    SEEN[2].store(u32::from_be_bytes(name[..4].try_into().unwrap()), SeqCst);
}

#[test]
fn a_page_callback_that_faults_is_put_down_to_its_module() {
    let _g = clean();
    for dev in DEVICES.iter().filter(|d| d.has_firmware()) {
        unsafe {
            let image = Image::read(*dev, "emulator");
            let (mut l, plan) = planned(*dev, &image, &[&LOCAL_PING_USER], &[LOCAL_PING]);
            l.capture(
                0,
                &packed(*dev, LOCAL_PING_USER.leaf, "dkm", LOCAL_PING_USER.nx),
            );
            let run = boot_run(&mut l, &plan, &[&LOCAL_PING_USER], false);
            assert!(
                run.is_up(PackageId(0)),
                "{}: {:?}",
                dev.name,
                run.refusal(0)
            );
            let module = ModuleEntries::loaded(0).expect("the module is loaded");
            PC.store(module.base + 2, SeqCst);
            let words = [core::ptr::null(); 2];
            assert_eq!(
                REAL_CORE.call_module_args(
                    1,
                    REAL_CORE.load_generation(1),
                    faulting_draw as *const (),
                    &words,
                ),
                dkrt_sdk::OK,
                "{}",
                dev.name
            );
            assert_eq!(
                (SEEN[0].load(SeqCst), SEEN[1].load(SeqCst)),
                (0, u32::from(crate::dlog::PHASE_CALLBACK)),
                "{}: record 0, running a callback",
                dev.name
            );
            assert_eq!(
                SEEN[2].load(SeqCst),
                u32::from_be_bytes(module.name[..4].try_into().unwrap()),
                "{}: the module's name",
                dev.name
            );
        }
        let _ = clean_state();
    }
}
