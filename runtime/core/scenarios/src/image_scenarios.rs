//! The flashed descriptors in a scenario: the tables of each built image, as `patchkit apply` wrote them, under the lifecycle's rules (docs/plans/extensibility.md, 4.1 and 4.2).
//! The rows are the fake's, so what is proved is what the descriptor says: its capacity, first number, columns, readers and grace.
use crate::image_descriptor::{built_devices, descriptor};
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::package::PackageId;
use dkrt_sdk::E_NOT_FOUND;
use dkrt_tables::{Quiet, TableDesc};
use dkrt_test_support::FakeCore;

const SERVICE: PackageId = PackageId(dkrt_abi::MAX_MODULES as u8);
const MODULE: PackageId = PackageId(0);

/// A core with `desc` as its one table and the handle the service opened in its start.
fn open(desc: TableDesc) -> (FakeCore, u32) {
    let core = FakeCore::new();
    core.set_tables(&[desc], 0xee);
    core.tables().begin_start(SERVICE);
    let h = core.table(desc.name());
    core.tables().end_start();
    assert!(h >= 0, "open: {h}");
    (core, h as u32)
}

#[test]
fn a_machine_row_of_the_flashed_descriptor_is_free_at_once_when_its_module_goes_and_a_service_row_waits_the_grace(
) {
    for device in built_devices() {
        let Some(desc) = descriptor(&device, "machine_types") else {
            continue;
        };
        assert!(
            desc.capacity() >= 8,
            "at least the run-time types the DSP has voice rows for"
        );
        // every class of reader reads the machine tables, so a service's rows wait the descriptor's grace
        assert!(desc.readers().has_task() && desc.readers().has_above_ui() && desc.grace() > 0);
        let (core, h) = open(desc);
        let width: usize = (0..desc.columns()).map(|c| desc.stride(c) as usize).sum();
        let row = vec![0x5a; width];
        // a module's row and the service's own (held) row for a number kept for an absent module
        let at = core.table_add(h, MODULE.0 + 1, 1, &row);
        assert_eq!(at, desc.first() as i32, "the first run-time type");
        assert_eq!(core.table_hold_free(h, 2, &row), desc.first() as i32 + 1);
        // the module stops: its row is the vacant value at once and free; the held row stays
        assert_eq!(core.tables().vacate(MODULE, false), 1);
        assert_eq!(core.table_row(h, 1), E_NOT_FOUND);
        assert_eq!(core.table_info(h).unwrap().held, 1);
        // the service stops: its rows hold the vacant value at once and are free only after the grace in UI passes
        assert_eq!(core.tables().vacate(SERVICE, true), 1);
        assert_eq!(core.tables().quiet(SERVICE), Quiet::Wait);
        for pass in 1..=desc.grace() as u32 {
            core.tables().clock().pass(1);
            let freed = core.tables().sweep();
            assert_eq!(freed, (pass == desc.grace() as u32) as u32, "{device}: pass {pass}");
        }
        assert_eq!(core.tables().quiet(SERVICE), Quiet::Yes);
    }
}
