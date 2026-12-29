use super::*;
use crate::boot::{boot_name, loads_reply, name_copy, rows, NAME_LEN};
use crate::module_entries::tests::host_module;
use crate::module_entries::ModuleEntries;
use crate::test_lock::LOCK;
use core::ptr::addr_of;
use dkrt_abi::plan::Verdict;
use dkrt_abi::state::BootRow;

/// A boot of `count` modules with no entries yet.
unsafe fn fresh_boot(count: u32) {
    *info() = dkrt_abi::resident::BootSummary::zero();
    info().count = count;
    info().magic = dkrt_abi::resident::BootSummary::MAGIC;
}

/// Module `k` has an entry that went through the boot's steps to ACTIVE.
unsafe fn active_module(k: usize) -> &'static mut dkrt_abi::module::ModuleEntry {
    host_module(k).used = 1;
    let e = ModuleEntries::get(k).unwrap();
    let mut row = BootRow::SELECTED;
    row.planned(Verdict::Accepted);
    row.init();
    row.finished(OK);
    row.set_name(b"a.dkm");
    e.set_row(&row);
    e
}

/// `path` as the NUL-terminated selection path the loader hands to `report_module`.
fn sel_path(p: &[u8]) -> [u8; SEL_PATH] {
    let mut out = [0u8; SEL_PATH];
    out[..p.len()].copy_from_slice(p);
    out
}

fn h(p: &str) -> u32 {
    let mut v = p.as_bytes().to_vec();
    v.push(0);
    unsafe { path_hash(v.as_ptr()) }
}

#[test]
fn a_module_report_counts_ok_and_logs_and_names_the_missing_service_on_an_import_error() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        fresh_boot(3);
        let mut missing = [0u8; NEEDS_LEN];
        missing[..8].copy_from_slice(b"usb-bulk");
        let before = core::ptr::read_volatile(core::ptr::addr_of!(crate::dlog::DKRT_LOG_COUNT));
        report_module(
            1,
            sel_path(b"mods/deep/a.dkm").as_ptr(),
            E_IMPORT,
            &missing,
            &[0; LOG_NAME],
        );
        assert_eq!(st().last_result, E_IMPORT);
        assert_eq!(info().loaded, 0, "only OK counts as loaded");
        // the event of the missing module: one MOD_NEEDS with the error flag, the selection index and the name words of the missing module (the host's reading of it is `runtime-log.test.ts`)
        let needs: std::vec::Vec<crate::dlog::Ev> = (0..crate::dlog::RING)
            .map(|i| (*addr_of!(crate::dlog::DKRT_LOG))[i])
            .filter(|e| e.seq > before && e.kind == logk::MOD_NEEDS)
            .collect();
        assert_eq!(needs.len(), 1, "one MOD_NEEDS for one import error");
        assert_eq!(
            (needs[0].flags & logk::F_ERROR, needs[0].a[0]),
            (logk::F_ERROR, 1)
        );
        assert_eq!(needs[0].a[1], u32::from_be_bytes(*b"usb-"));
        // another error keeps no needs event, and neither does an import error with no name
        let before = core::ptr::read_volatile(core::ptr::addr_of!(crate::dlog::DKRT_LOG_COUNT));
        report_module(
            0,
            sel_path(b"a.dkm").as_ptr(),
            E_INIT,
            &missing,
            &[0; LOG_NAME],
        );
        report_module(
            1,
            sel_path(b"b.dkm").as_ptr(),
            E_IMPORT,
            &[0; NEEDS_LEN],
            &[0; LOG_NAME],
        );
        let again = (0..crate::dlog::RING)
            .map(|i| (*addr_of!(crate::dlog::DKRT_LOG))[i])
            .filter(|e| e.seq > before && e.kind == logk::MOD_NEEDS)
            .count();
        assert_eq!(again, 0);
        // OK counts, LOADING does not (the DSP part reports later)
        report_module(
            0,
            sel_path(b"x/ok.dkm").as_ptr(),
            OK,
            &[0; NEEDS_LEN],
            &[0; LOG_NAME],
        );
        report_module(
            1,
            sel_path(b"x/dsp.dkm").as_ptr(),
            LOADING,
            &[0; NEEDS_LEN],
            &[0; LOG_NAME],
        );
        assert_eq!(info().loaded, 1);
    }
}

#[test]
fn a_provider_report_is_a_log_event_only_and_a_dsp_report_updates_one_row() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        fresh_boot(2);
        for k in 0..2 {
            let e = active_module(k);
            let mut row = *e.row();
            row = BootRow::SELECTED;
            row.planned(Verdict::Accepted);
            row.init();
            row.finished(LOADING);
            e.set_row(&row);
        }
        let (kept, loaded) = (rows(), info().loaded);
        report_provider(b"services/lfo.dks", OK, 0x1234, 0x0010_0000);
        report_provider(b"services/x", E_FORMAT, 0, 0);
        assert_eq!((rows().states, info().loaded), (kept.states, loaded));
        report_dsp(0, OK);
        assert_eq!(
            (rows().results[0], rows().states[0], info().loaded),
            (OK, STATE_ACTIVE, 1)
        );
        assert_eq!(
            (rows().results[1], rows().states[1]),
            (0, STATE_DSP_LOADING),
            "the other row is untouched"
        );
        report_dsp(1, E_INIT);
        assert_eq!(
            (rows().results[1], rows().states[1], info().loaded),
            (E_INIT, STATE_FAILED, 1)
        );
        // an index past the selection changes nothing
        let before = (rows().results, rows().states, info().loaded);
        report_dsp(BOOT_ROWS as u32, E_INIT);
        assert_eq!((rows().results, rows().states, info().loaded), before);
    }
}

#[test]
fn a_dsp_report_for_a_module_that_is_not_waiting_for_its_dsp_changes_nothing() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        fresh_boot(2);
        active_module(0);
        let failed = host_module(1);
        failed.used = 0;
        ModuleEntries::get(1).unwrap().row_mut().restart();
        ModuleEntries::get(1)
            .unwrap()
            .row_mut()
            .loaded(E_INIT, &[0; NEEDS_LEN]);
        let before = (rows().results, rows().states, info().loaded);
        report_dsp(0, E_INIT);
        report_dsp(1, OK);
        assert_eq!((rows().results, rows().states, info().loaded), before);
    }
}

#[test]
fn a_take_down_marks_an_active_module_failed_once_and_corrects_the_loaded_count() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        fresh_boot(2);
        active_module(0);
        info().loaded = 1;
        report_taken_down(0, E_MISSING);
        assert_eq!(
            (rows().states[0], rows().results[0], info().loaded),
            (STATE_FAILED, E_MISSING, 0)
        );
        report_taken_down(0, E_INIT);
        assert_eq!(
            (rows().results[0], info().loaded),
            (E_MISSING, 0),
            "a second take-down changes nothing"
        );
        // the record was already demoted by the take-down itself: the failure is what the row says, and the count was corrected when it went
        let e = active_module(1);
        e.row_mut().unloaded();
        info().loaded = 0;
        report_taken_down(1, E_MISSING);
        assert_eq!(
            (rows().states[1], rows().results[1], info().loaded),
            (STATE_FAILED, E_MISSING, 0)
        );
        // no entry, no row: only the event
        report_taken_down(5, E_MISSING);
    }
}

#[test]
fn a_live_load_puts_the_end_state_in_the_row_of_the_entry_and_the_index_joins_the_count() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        fresh_boot(1);
        active_module(0);
        // a new index with a record that the load placed (INIT): ACTIVE with its name
        host_module(2).used = 1;
        ModuleEntries::get(2).unwrap().row_mut().restart();
        account_load(
            2,
            sel_path(b"modules/new.dkm").as_ptr(),
            OK,
            [0; NEEDS_LEN],
            &[0; LOG_NAME],
        );
        assert_eq!(
            (
                rows().states[2],
                rows().results[2],
                info().count,
                info().loaded
            ),
            (STATE_ACTIVE, OK, 3, 1)
        );
        assert_eq!(&boot_name(2)[..8], b"new.dkm\0");
        // a failed load that left a record (torn down) is FAILED with its status and the missing module
        host_module(1).used = 0;
        ModuleEntries::get(1).unwrap().row_mut().restart();
        let mut missing = [0u8; NEEDS_LEN];
        missing[..3].copy_from_slice(b"usb");
        account_load(
            1,
            sel_path(b"modules/b.dkm").as_ptr(),
            E_IMPORT,
            missing,
            &[0; LOG_NAME],
        );
        assert_eq!(
            (rows().states[1], rows().results[1]),
            (STATE_FAILED, E_IMPORT)
        );
        assert_eq!(&rows().needs[1][..3], b"usb");
        // a load that placed nothing leaves an index with no entry without a row and without a count
        let count = info().count;
        account_load(
            6,
            sel_path(b"modules/none.dkm").as_ptr(),
            E_NOT_FOUND,
            [0; NEEDS_LEN],
            &[0; LOG_NAME],
        );
        assert_eq!(info().count, count);
        assert_eq!(st().last_result, E_NOT_FOUND);
    }
}

#[test]
fn a_live_load_starts_an_active_module_over_and_drops_the_count_once() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        fresh_boot(2);
        active_module(0);
        active_module(1);
        info().loaded = 2;
        begin_live(0);
        assert_eq!((rows().states[0], info().loaded), (STATE_INIT, 1));
        begin_live(0);
        assert_eq!(info().loaded, 1, "an INIT module is not counted again");
        // an unloaded module restarts too; an index with no entry has nothing to restart
        begin_live(4);
        assert_eq!(rows().states[4], STATE_SELECTED);
    }
}

#[test]
fn an_index_is_picked_by_the_hash_of_the_path_its_entry_kept_from_the_boot() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        fresh_boot(2);
        for (k, p) in ["modules/a.dkm", "modules/b.dkm"].iter().enumerate() {
            let e = active_module(k);
            e.row_mut().set_boot_path(h(p));
        }
        let mut live = [false; BOOT_ROWS];
        live[1] = true;
        assert_eq!(
            live_index(b"modules/c.dkm\0".as_ptr(), &live),
            Ok(2),
            "both indices are owned by a boot path: a new index past the count"
        );
        live[1] = false;
        live[0] = true;
        assert_eq!(
            live_index(b"modules/b.dkm\0".as_ptr(), &live),
            Ok(1),
            "b comes back to its own index"
        );
        live[0] = false;
        assert_eq!(live_index(b"modules/b.dkm\0".as_ptr(), &live), Ok(1));
        live[1] = true;
        live[0] = true;
        assert_eq!(
            live_index(b"modules/new.dkm\0".as_ptr(), &live),
            Ok(2),
            "a new index past the count"
        );
    }
}

#[test]
fn the_loads_reply_and_the_c_view_come_from_the_entries_and_the_rules() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        fresh_boot(3);
        crate::selection::REC = dkrt_sdk::sel::Record::empty();
        crate::selection::REC.paths[0][..14].copy_from_slice(b"modules/a.dkm\0");
        crate::selection::REC.paths[1][..14].copy_from_slice(b"modules/b.dkm\0");
        crate::selection::REC.paths[2][..14].copy_from_slice(b"modules/c.dkm\0");
        active_module(0);
        let mut out = [0u8; dkrt_abi::state::loads_len(BOOT_ROWS)];
        // the boot loop is not over: the two without entries are SELECTED
        let n = loads_reply(&mut out);
        assert_eq!(n, dkrt_abi::state::loads_len(3));
        let entry = |k: usize| 2 + k * dkrt_abi::state::LOADS_ENTRY;
        assert_eq!(
            (out[entry(0) + 4], out[entry(1) + 4], out[entry(2) + 4]),
            (STATE_ACTIVE, STATE_SELECTED, STATE_SELECTED)
        );
        // over: they did not get a record
        info().settled = 1;
        loads_reply(&mut out);
        assert_eq!(out[entry(1) + 4], STATE_FAILED);
        assert_eq!(out[entry(1)..entry(1) + 4], (E_NOMEM as u32).to_be_bytes());
        assert_eq!(&out[entry(1) + 28..entry(1) + 34], b"b.dkm\0");
        // a safe boot shows them SKIPPED
        info().safe = 1;
        loads_reply(&mut out);
        assert_eq!(out[entry(2) + 4], STATE_SKIPPED);
        assert_eq!(
            out[entry(2)..entry(2) + 4],
            (E_SAFE_MODE as u32).to_be_bytes()
        );
        let c = rows();
        assert_eq!(
            (c.states[0], c.states[2], c.version),
            (STATE_ACTIVE, STATE_SKIPPED, 1)
        );
        assert_eq!(c.count, 3);
        // the name of an index
        let mut name = [0u8; NAME_LEN];
        assert_eq!(name_copy(2, name.as_mut_ptr()), OK);
        assert_eq!(&name[..6], b"c.dkm\0");
        assert_eq!(name_copy(BOOT_ROWS, name.as_mut_ptr()), E_NOT_FOUND);
    }
}

#[test]
fn a_load_is_an_error_event_only_for_a_failure() {
    assert_eq!(load_flags(OK), dlog::INFO);
    assert_eq!(load_flags(LOADING), dlog::INFO);
    assert_eq!(load_flags(E_INIT), logk::F_ERROR);
    assert_eq!(load_flags(E_FORMAT), logk::F_ERROR);
}
