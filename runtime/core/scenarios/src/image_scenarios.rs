//! The flashed descriptors in a scenario: the tables of each built image, as `patchkit apply` wrote them, under the lifecycle's rules (docs/plans/extensibility.md, 4.1 and 4.2).
//! The rows are the fake's, so what is proved is what the descriptor says: its capacity, first number, columns, readers and grace.
use crate::image_descriptor::{built_devices, descriptor};
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::package::PackageId;
use dkrt_sdk::E_NOT_FOUND;
use dkrt_tables::{Quiet, TableDesc};
use dkrt_test_support::FakeCore;

const SERVICE: PackageId = PackageId(dkrt_abi::PROVIDER_BASE as u8);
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
            assert_eq!(
                freed,
                (pass == desc.grace() as u32) as u32,
                "{device}: pass {pass}"
            );
        }
        assert_eq!(core.tables().quiet(SERVICE), Quiet::Yes);
    }
}

/// The reload of a machine module on the flashed `machine_types` descriptor of each built image: the type number of the machine stays (the service parks the row of the stopped copy as a
/// held placeholder, the new copy takes the same row back with no vacant state between), a plain stop leaves the row at its boot value at once, and a stop of the service
/// rewrites what it holds. The service reads its rows back through the table (`table_read`).
#[test]
fn a_machine_type_keeps_its_number_over_a_module_reload_and_the_rows_are_the_boot_values_after_the_stops(
) {
    use dkrt_table_fakes::Write;
    for device in built_devices() {
        let Some(desc) = descriptor(&device, "machine_types") else {
            continue;
        };
        let (core, h) = open(desc);
        let width: usize = (0..desc.columns()).map(|c| desc.stride(c) as usize).sum();
        let (loaded, placeholder, again) =
            (vec![0x11; width], vec![0x22; width], vec![0x33; width]);
        let (at, key) = (desc.first() as u32 + 3, 0x7e57);
        let first_column = |core: &FakeCore, row: u32| {
            let mut b = vec![0u8; desc.stride(0) as usize];
            assert_eq!(core.table_read(h, row, 0, &mut b), 0, "{device}: read");
            b
        };
        // the module's machine is in its row
        assert_eq!(core.table_add_at(h, at, MODULE.0 + 1, key, &loaded), 0);
        assert_eq!(first_column(&core, at), vec![0x11; desc.stride(0) as usize]);
        // the module reloads: the service keeps the number as its own row, the stop of the old copy leaves it alone
        assert_eq!(core.table_park(h, at, &placeholder), 0);
        assert_eq!(
            core.tables().vacate(MODULE, false),
            0,
            "{device}: nothing leased is left"
        );
        assert_eq!(core.table_consumer(h, at), 0);
        assert_eq!(
            core.table_row(h, key),
            at as i32,
            "{device}: the number stays"
        );
        assert_eq!(first_column(&core, at), vec![0x22; desc.stride(0) as usize]);
        // the new copy takes the same row: no row is vacated between
        core.tables().writer_mut().clear_log();
        let new = PackageId(1);
        assert_eq!(core.table_add_at(h, at, new.0 + 1, key, &again), 0);
        assert!(
            !core
                .tables()
                .writer()
                .log()
                .iter()
                .any(|w| matches!(w, Write::Vacate { .. })),
            "{device}: the row is never in the vacant state while the number changes hands"
        );
        assert_eq!(first_column(&core, at), vec![0x33; desc.stride(0) as usize]);
        // a plain stop of the module: the row holds its boot value at once and is free (the fake's vacant byte)
        assert_eq!(core.tables().vacate(new, false), 1);
        assert_eq!(first_column(&core, at), vec![0xee; desc.stride(0) as usize]);
        assert_eq!(core.table_row(h, key), E_NOT_FOUND);
        // an absent module's number is held again; the service's stop rewrites the held row at once
        assert_eq!(core.table_hold(h, at, key, &placeholder), 0);
        assert_eq!(core.tables().vacate(SERVICE, true), 1);
        assert_eq!(first_column(&core, at), vec![0xee; desc.stride(0) as usize]);
    }
}
