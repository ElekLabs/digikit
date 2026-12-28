//! More than eight modules: memory is the only limit. Twelve live modules each have their record, index and acceptance; a load whose memory is refused leaves nothing, at every
//! step of the load that takes memory; one module goes and comes back among the others; and the arena fit counts every record, so the thirteenth fits exactly when its claim, its
//! record and the settle block fit what is free. The loader is the real one over the fakes (`FakeImages` hands out arena blocks and can refuse the n-th).
use super::fit_check::{arena_limit, arena_used, settle};
use super::*;
use crate::package::reload::Change;

/// Module `k` (1 and up): store path, a name no other module has and a key of its own (module 0 has the keys 1 and 2).
fn path_of(k: usize) -> Vec<u8> {
    std::format!("mods/m{k}.dkm\0").into_bytes()
}

fn put_module(l: &mut Fake, k: usize, arena: u32) {
    let path = path_of(k);
    l.m.files.insert(
        path[..path.len() - 1].to_vec(),
        claiming_file(b'a' + k as u8, &[10 + k as u32], arena),
    );
}

#[test]
fn twelve_modules_load_each_at_its_own_index_with_its_own_record() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let mut l = live_a();
        let mut rt = adopt(&mut l, &[0]);
        for k in 1..12 {
            put_module(&mut l, k, 0);
            assert_eq!(rt.live_load(k, path_of(k).as_ptr()), OK, "module {k}");
            row_loaded(k);
        }
        assert_eq!(
            set_of(l.live_at(BOOT_ROWS)),
            (0..12).collect::<Vec<_>>(),
            "every module is live at its index"
        );
        for k in 0..12 {
            assert_eq!(
                (
                    records::module(k).used,
                    l.sel_of(k) as usize,
                    l.tables.is_accepted(k)
                ),
                (1, k, true),
                "module {k}: a used record, its own index, accepted"
            );
        }
        assert_eq!(
            records::module(12).used,
            0,
            "no record past the loaded ones"
        );
        // the services were offered the key of every module: each module's table is kept at its index
        for k in 1..12 {
            assert!(l.tables.is_kept(k), "module {k}: its header table is kept");
        }
    }
}

#[test]
fn a_load_whose_memory_is_refused_leaves_nothing_whichever_step_it_was() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let mut l = live_a();
        let mut rt = adopt(&mut l, &[0]);
        for k in 1..12 {
            put_module(&mut l, k, 0);
            assert_eq!(rt.live_load(k, path_of(k).as_ptr()), OK, "module {k}");
            row_loaded(k);
        }
        put_module(&mut l, 12, 0);
        // the allocations one successful load makes: the settle block, then the module's own blocks; count them with a load that is undone
        let before = l.m.allocs;
        assert_eq!(rt.live_load(12, path_of(12).as_ptr()), OK);
        let steps = l.m.allocs - before;
        assert!(
            steps >= 2,
            "a load takes at least the settle block and a block of its own"
        );
        l.m.fail_alloc = None;
        l.p.clock.set(None);
        assert_eq!(l.reload_quiesce(12), OK);
        assert_eq!(rt.unload(12), Change::Over(OK));
        l.retire_index(12);
        for step in 1..=steps {
            let (held, live) = (l.m.held(), set_of(l.live_at(BOOT_ROWS)));
            l.m.fail_alloc = Some(l.m.allocs + step);
            assert_eq!(
                rt.live_load(12, path_of(12).as_ptr()),
                E_NOMEM,
                "allocation {step} of the load refused"
            );
            l.m.fail_alloc = None;
            assert_eq!(
                l.m.held(),
                held,
                "step {step}: the arena holds what it held"
            );
            assert_eq!(
                (set_of(l.live_at(BOOT_ROWS)), records::module(12).used),
                (live, 0),
                "step {step}: no module and no record came of it"
            );
        }
        // the memory comes back: the same file loads
        assert_eq!(rt.live_load(12, path_of(12).as_ptr()), OK);
        assert_eq!(set_of(l.live_at(BOOT_ROWS)), (0..13).collect::<Vec<_>>());
    }
}

#[test]
fn one_of_twelve_modules_is_unloaded_and_loaded_again_and_the_others_are_not_touched() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let mut l = live_a();
        let mut rt = adopt(&mut l, &[0]);
        for k in 1..12 {
            put_module(&mut l, k, 0);
            assert_eq!(rt.live_load(k, path_of(k).as_ptr()), OK, "module {k}");
            row_loaded(k);
        }
        let others: Vec<(u32, u8)> = (0..12)
            .filter(|&k| k != 7)
            .map(|k| (records::module(k).base, l.sel_of(k)))
            .collect();
        l.p.clock.set(None);
        assert_eq!(l.reload_quiesce(7), OK);
        assert_eq!(rt.unload(7), Change::Over(OK));
        l.retire_index(7);
        assert_eq!(
            (records::module(7).used, set_of(l.live_at(BOOT_ROWS))),
            (0, (0..12).filter(|&k| k != 7).collect::<Vec<_>>()),
            "only module 7 is gone"
        );
        assert_eq!(rt.live_load(7, path_of(7).as_ptr()), OK, "it loads again");
        row_loaded(7);
        assert_eq!(l.sel_of(7), 7, "at the index it had");
        assert_eq!(
            (0..12)
                .filter(|&k| k != 7)
                .map(|k| (records::module(k).base, l.sel_of(k)))
                .collect::<Vec<_>>(),
            others,
            "no other module moved or changed index"
        );
        assert_eq!(set_of(l.live_at(BOOT_ROWS)), (0..12).collect::<Vec<_>>());
    }
}

/// The fit counts every module's record: with nine modules claiming a share of the arena each, the tenth fits when its claim, its record and the settle block fit what is
/// free, and the check refuses it (nothing placed) one unit over; a claim over what is free is refused by the load itself.
#[test]
fn the_fit_of_the_tenth_module_counts_the_records_of_the_nine() {
    let _g = LOCK.lock_with_package().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let mut l = live_a();
        let mut rt = adopt(&mut l, &[0]);
        let limit = arena_limit(&mut rt);
        let share = (limit / 16) & !15; // claims are placed in 16-byte units
        for k in 1..10 {
            put_module(&mut l, k, share);
            assert_eq!(rt.live_load(k, path_of(k).as_ptr()), OK, "module {k}");
            row_loaded(k);
        }
        let free = limit - arena_used(&mut rt);
        // the ledger holds the nine modules loaded here (module 0 was there before the manager): each has the same record beside its claim
        let record = (arena_used(&mut rt) - 9 * share) / 9;
        let most = free - record - settle();
        put_module(&mut l, 10, most + 1);
        let held = l.m.held();
        assert_eq!(rt.live_check_load(10, path_of(10).as_ptr()), E_PLAN_FIT);
        put_module(&mut l, 10, free + 1);
        assert_eq!(rt.live_load(10, path_of(10).as_ptr()), E_PLAN_FIT);
        assert_eq!((l.m.held(), records::module(10).used), (held, 0));
        put_module(&mut l, 10, most);
        assert_eq!(rt.live_check_load(10, path_of(10).as_ptr()), OK);
        assert_eq!(rt.live_load(10, path_of(10).as_ptr()), OK);
        assert_eq!(
            limit - arena_used(&mut rt),
            settle(),
            "the tenth leaves the room of the settle block (taken and given back by every load) and no more"
        );
    }
}
