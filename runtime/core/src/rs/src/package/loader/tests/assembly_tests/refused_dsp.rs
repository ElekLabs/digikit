//! A module with DSP code that the arena has no block for, over the real packed outputs: the loader reserves its DSP range and copies its DSP image first, so the refusal has
//! to give them back. The card's blocks do not hold the DSP image copy (it comes from `arena::alloc`), so its release is not seen here: that is
//! `cleanup_tests::never_started_cancel_is_reclaimable`.
use super::*;

type Runtime = crate::package::lifecycle::Rt<FakePlatform, Card, DeviceRegistry>;

/// What a boot of `[DYN_MACHINE, SINE]` leaves; `full` is the block size that finds the arena full.
struct Left {
    /// The boot's load result of each module.
    results: [i32; 2],
    /// The DSP range length of each module record.
    ranges: [u32; 2],
    /// The services that hold voice rows for each module record.
    sections: [u8; 2],
    blocks: usize,
    /// The second module's record holds its row only, and its block is live.
    record_only: bool,
    /// The bytes of the second module's block.
    second_block: Option<u32>,
}

unsafe fn boot_two(dev: Dev, image: &Image, full: Option<u32>) -> Left {
    // the services of the boot before this one are stopped, and their tables are empty
    let _g = clean();
    let modules = [&DYN_MACHINE, &SINE];
    let (mut l, plan) = planned(dev, image, &modules, &SERVICES);
    let mut rows_words = image.words("rows_info");
    rows_words.resize(128, 0);
    let _rows = crate::package::cleanup_tests::RowsInfoGuard::set(rows_words.as_ptr());
    l.m.real_rows = true;
    l.m.fail_size = full;
    let _dsp = dsp_env(dev, &l, &plan);
    let rec = boot_record(&[DYN_MACHINE.leaf, SINE.leaf]);
    let mut rt = Box::new(Runtime::new(&mut l as *mut _));
    rt.boot(&dkrt_abi::boot_paths::BootPaths::of_head(&rec));
    let sections = |k: u8| {
        let mut out = [0u8; 256];
        crate::package::module_cmds::put_sections(
            &crate::package::handlers::services(),
            k + 1,
            &mut out,
        )
        .expect("the sections fit");
        out[0]
    };
    let second = records::module(1);
    let left = Left {
        results: [
            crate::boot::rows().results[0],
            crate::boot::rows().results[1],
        ],
        ranges: [
            crate::package::dsp::col().mod_len[0],
            crate::package::dsp::col().mod_len[1],
        ],
        sections: [sections(0), sections(1)],
        blocks: l.m.live.len(),
        record_only: records::index()
            .get(1)
            .is_some_and(|r| r.is_imageless() && l.m.live.iter().any(|(a, _)| *a == r.block())),
        second_block: l
            .m
            .live
            .iter()
            .find(|(a, _)| second.size != 0 && *a == second.base)
            .map(|(_, mem)| mem.len() as u32 * 16),
    };
    let _ = clean_state();
    left
}

#[test]
fn a_refused_module_with_dsp_code_leaves_no_dsp_range_no_row_and_no_module_block_but_its_record() {
    for dev in DEVICES.iter().copied().filter(Dev::has_firmware) {
        let image = Image::read(dev, "emulator");
        unsafe {
            // both load: the second takes a DSP range and a voice row, and the card names the size of its block
            let ok = boot_two(dev, &image, None);
            assert_eq!(ok.results, [LOADING, LOADING], "{}", dev.name);
            assert!(ok.ranges[0] != 0 && ok.ranges[1] != 0, "{}", dev.name);
            assert_eq!(ok.sections, [1, 1], "{}: a voice row each", dev.name);
            let block = ok.second_block.expect("the module has a block");

            let refused = boot_two(dev, &image, Some(block));
            assert_eq!(refused.results, [LOADING, E_NOMEM], "{}", dev.name);
            assert_eq!(
                refused.ranges,
                [ok.ranges[0], 0],
                "{}: DSP ranges",
                dev.name
            );
            assert_eq!(refused.sections, [1, 0], "{}: rows", dev.name);
            assert!(refused.record_only, "{}", dev.name);
            // a loaded machine module holds two blocks, its own and the register section of what it declares; a refused one holds its image-less record alone
            assert_eq!(refused.blocks + 1, ok.blocks, "{}: card blocks", dev.name);
        }
    }
}
