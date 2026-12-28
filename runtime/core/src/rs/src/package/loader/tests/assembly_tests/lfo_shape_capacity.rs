//! What a shape module takes of the runtime's memory, over the real packed `lfo` service and `lfo-shape` fixture: the shape takes one module record and its arena, nothing is refused,
//! and taking it down gives the arena and the record back, as they were before the first load.
use super::*;
use crate::package::reload::Change;
use dkrt_abi::plan::POOL_ARENA;
use dkrt_fit::ledger::{Owner, PoolKey};

type Runtime = crate::package::lifecycle::Rt<FakePlatform, Card, DeviceRegistry>;

/// The arena in use, as the manager's ledger holds it (the claim of every module and service and the bytes the loader keeps for their records).
fn arena_used(rt: &mut Runtime) -> u32 {
    rt.manager()
        .unwrap()
        .ledger()
        .pool_report(PoolKey::new(Owner::Core, POOL_ARENA))
        .expect("the core declares the arena")
        .used()
}

#[test]
fn a_shape_takes_one_module_record_and_arena_and_unloading_it_gives_them_back() {
    let _g = clean();
    for dev in DEVICES.iter().filter(|d| d.has_firmware()) {
        let image = Image::read(*dev, "emulator");
        unsafe {
            // before the first load: the same card and no selection
            let (mut l, plan) = planned(*dev, &image, &[&LFO_SHAPE], &SERVICES);
            let _dsp = dsp_env(*dev, &l, &plan);
            let rec = boot_record(&[]);
            let mut rt = Box::new(Runtime::new(&mut l as *mut _));
            rt.boot(&dkrt_abi::boot_paths::BootPaths::of_head(&rec));
            let before = (arena_used(&mut rt), records::module(0).used);
            assert_eq!(before.1, 0, "{}: no module record is in use", dev.name);
            drop(rt);
            let _ = clean_state();

            let (mut l, plan) = planned(*dev, &image, &[&LFO_SHAPE], &SERVICES);
            let _dsp = dsp_env(*dev, &l, &plan);
            let rec = boot_record(&[LFO_SHAPE.leaf]);
            let mut rt = Box::new(Runtime::new(&mut l as *mut _));
            rt.boot(&dkrt_abi::boot_paths::BootPaths::of_head(&rec));
            assert_eq!(
                rt.refusal(0),
                None,
                "{}: the shape is not refused",
                dev.name
            );
            assert_eq!(
                crate::boot::rows().results[0],
                OK,
                "{}: nothing failed to load",
                dev.name
            );
            let loaded = (arena_used(&mut rt), records::module(0).used);
            assert_eq!(loaded.1, before.1 + 1, "{}: one module record", dev.name);
            assert!(
                loaded.0 > before.0,
                "{}: the module and its record block take arena",
                dev.name
            );

            assert_eq!(rt.unload(0), Change::Over(OK), "{}", dev.name);
            assert_eq!(
                (arena_used(&mut rt), records::module(0).used),
                before,
                "{}: the arena and the record are as before the load",
                dev.name
            );
        }
        let _ = clean_state();
    }
}
