//! A module's record at the tail of its arena block: placed with the block, released with it.
use super::*;
use crate::package::records::RecordBlock;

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
            (st().modules[0].used, dsp::ds().mod_len[0], l.m.live.len()),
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
            st().modules[0].base,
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
        assert_eq!(rt.unload(0), OK);
        assert!(records::index().get(0).is_none(), "the record is withdrawn");
        assert!(l.m.live.is_empty(), "the one block went back to the arena");
    }
}

#[test]
fn a_reload_places_a_new_record_and_the_old_block_is_free() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let mut l = live_a_with_b();
        let mut rt = adopt(&mut l, &[0]);
        let old = st().modules[0].base;
        l.p.clock.set(None);
        assert_eq!(l.reload_quiesce(0), OK);
        assert_eq!(rt.unload(0), OK);
        l.retire_index(0);
        assert_eq!(rt.live_load(0, PATH.as_ptr()), OK);
        let record = records::index()
            .get(0)
            .expect("the new load has its record");
        assert_ne!(record.block(), old, "a new block");
        assert_eq!(record.block(), st().modules[0].base);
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
        assert_eq!(st().modules[0].used, 0);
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
