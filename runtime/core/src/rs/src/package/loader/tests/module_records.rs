//! A module's record at the tail of its arena block: placed with the block, released with it.
use super::*;
use crate::package::records::RecordBlock;
use crate::package::reload::Change;
use dkrt_abi::state::BootRow;

/// Module `a` of these tests: a 32-byte image and no settings part.
fn plain_block() -> RecordBlock {
    RecordBlock::new(32, None)
}

#[test]
fn a_placement_that_finds_no_memory_leaves_the_index_the_cells_and_the_arena_as_they_were() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let mut l = loader(Init::Ok);
        l.m.fail_alloc = Some(1);
        assert_eq!(l.load(PATH.as_ptr()), E_NOMEM);
        assert!(records::index().get(0).is_none(), "no record was enrolled");
        assert_eq!(
            (
                crate::package::records::module(0).used,
                crate::package::dsp::col().mod_len[0],
                l.m.live.len()
            ),
            (0, 0, 0),
            "no cell, DSP reservation or block was kept"
        );
        assert!(!l.m.log.iter().any(|e| matches!(e, Ev::Init(..))));
        // the same slot still takes the file once the arena has room
        assert_eq!(l.load(PATH.as_ptr()), OK);
        assert!(records::index().get(0).is_some());
    }
}

#[test]
fn a_loaded_module_has_its_record_in_the_block_and_an_unload_returns_the_whole_block() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let mut l = live_a();
        let record = records::index().get(0).expect("the placement enrolled it");
        assert_eq!(
            record.block(),
            crate::package::records::module(0).base,
            "the block is the image's"
        );
        assert_eq!(record.block_bytes(), plain_block().bytes());
        assert!(
            l.m.log
                .iter()
                .any(|e| matches!(e, Ev::Alloc(_, n) if *n == plain_block().bytes())),
            "the arena was asked for the image, the bss and the record in one block"
        );
        let mut rt = adopt(&mut l, &[0]);
        l.p.clock.set(None);
        assert_eq!(l.reload_quiesce(0), OK);
        assert_eq!(rt.unload(0), Change::Over(OK));
        let kept = records::index().get(0).expect("the module's row stays");
        assert!(
            kept.is_imageless(),
            "the module's record is withdrawn: what stays is the row's"
        );
        assert_eq!(
            l.m.live.len(),
            1,
            "the module's block went back to the arena and one small record took its row"
        );
    }
}

#[test]
fn a_reload_places_a_new_record_and_the_old_block_is_free() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let mut l = live_a_with_b();
        let mut rt = adopt(&mut l, &[0]);
        let old = crate::package::records::module(0).base;
        l.p.clock.set(None);
        assert_eq!(l.reload_quiesce(0), OK);
        assert_eq!(rt.unload(0), Change::Over(OK));
        l.retire_index(0);
        assert_eq!(rt.live_load(0, PATH.as_ptr()), OK);
        let record = records::index()
            .get(0)
            .expect("the new load has its record");
        assert_ne!(record.block(), old, "a new block");
        assert_eq!(record.block(), crate::package::records::module(0).base);
        assert_eq!(
            l.m.live.len(),
            1,
            "the old block is free: only the new one is live"
        );
    }
}

#[test]
fn a_module_that_registered_settings_in_init_and_was_refused_at_the_commit_leaves_nothing() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        use dkrt_abi::service::commit_phase::PREPARE;
        let mut file = module_file_with(&[], &[b"dk_workbench_register"]);
        file[dkheader::H_NAME as usize..dkheader::H_NAME as usize + 3].copy_from_slice(b"t/m");
        seal(&mut file);
        let mut l = loader_of(Init::RegistersSettings, file);
        REGISTERED.store(i32::MIN, std::sync::atomic::Ordering::SeqCst);
        l.r.service.refuse = Some((PREPARE, E_TYPE_USED));
        assert_eq!(l.load(PATH.as_ptr()), E_TYPE_USED);
        assert_eq!(
            REGISTERED.load(std::sync::atomic::Ordering::SeqCst),
            OK,
            "the part was in the block while init ran"
        );
        assert!(
            l.m.live.is_empty(),
            "the block, with its record and part, is free"
        );
        assert!(records::index().get(0).is_none());
        assert_eq!(crate::package::module_ui::instance(0), 0);
        assert_eq!(crate::package::records::module(0).used, 0);
    }
}

#[test]
fn a_module_that_imports_the_register_call_gets_the_part_and_one_that_does_not_gets_none() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let mut l = loader(Init::Ok);
        assert_eq!(l.load(PATH.as_ptr()), OK);
        assert!(records::index().get(0).unwrap().ui_part().is_null());
        let mut with = loader_of(Init::Ok, module_file_with(&[], &[b"dk_workbench_register"]));
        assert_eq!(with.load(PATH.as_ptr()), OK);
        assert!(!records::index().get(0).unwrap().ui_part().is_null());
        assert_eq!(
            records::index().get(0).unwrap().block_bytes(),
            RecordBlock::new(32, Some(crate::package::module_ui::PART)).bytes()
        );
    }
}

/// The row of a module that did not load because `code`, with its name.
fn refused_row(code: i32, name: &[u8]) -> BootRow {
    let mut row = BootRow::SELECTED;
    row.set_result(code);
    row.set_needs(b"missing-mod\0");
    row.set_name(name);
    row
}

#[test]
fn a_refused_module_keeps_its_row_in_an_image_less_record_and_a_load_into_its_slot_frees_it() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let mut l = loader(Init::Ok);
        let row = refused_row(E_IMPORT, b"mod.dkm");
        assert_eq!(l.keep_row(0, &row), OK);
        let record = records::index().get(0).expect("the slot has a record");
        assert!(record.is_imageless());
        assert_eq!(
            record.entry().row(),
            &row,
            "the name, the needs and the result are readable"
        );
        assert_eq!(record.block_bytes(), RecordBlock::imageless().bytes());
        assert_eq!(
            crate::package::records::module(0).used,
            0,
            "the module is not loaded"
        );
        assert_eq!(l.m.live.len(), 1, "one small block");
        // a second pass sets the row of the record it has
        let other = refused_row(E_INIT, b"mod.dkm");
        assert_eq!(l.keep_row(0, &other), OK);
        assert_eq!(records::index().get(0).unwrap().entry().row(), &other);
        assert_eq!(l.m.live.len(), 1);
        // the slot still takes a file: the new block comes first, then the image-less one goes
        assert_eq!(l.load(PATH.as_ptr()), OK);
        let record = records::index().get(0).expect("the new record");
        assert!(!record.is_imageless());
        assert_eq!(record.block(), crate::package::records::module(0).base);
        assert_eq!(l.m.live.len(), 1, "only the module's block is live");
        assert_eq!(
            &record.entry().row().name()[..7],
            b"mod.dkm",
            "the slot keeps the name of its row"
        );
    }
}

#[test]
fn an_image_less_record_that_finds_no_room_leaves_the_slot_empty() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let mut l = loader(Init::Ok);
        l.m.fail_alloc = Some(1);
        assert_eq!(l.keep_row(1, &BootRow::SELECTED), E_NOMEM);
        assert!(records::index().get(1).is_none());
        assert!(l.m.live.is_empty());
    }
}

#[test]
fn a_loaded_module_keeps_its_record_when_the_pass_names_it() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let mut l = live_a();
        let block = records::index().get(0).unwrap().block();
        assert_eq!(l.keep_row(0, &BootRow::SELECTED), OK);
        let record = records::index().get(0).unwrap();
        assert!(!record.is_imageless());
        assert_eq!(
            record.entry().row(),
            &BootRow::SELECTED,
            "the module's row is the pass's"
        );
        assert_eq!(record.block(), block);
        assert_eq!(l.m.live.len(), 1);
    }
}
