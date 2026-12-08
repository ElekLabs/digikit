use super::*;
use crate::fake_platform::test_arena::ScriptedArena;
use crate::test_lock::LOCK;

fn name(n: usize) -> std::string::String {
    std::format!("modules/machine/a-m{n}.dkm")
}

#[test]
fn a_path_is_added_at_the_end_and_checked() {
    let _l = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let _a = ScriptedArena::up();
    unsafe {
        let mut l = PathList::empty();
        assert_eq!(l.push(b"modules/fx/c-d.dkm"), Ok(()));
        assert_eq!(l.push(b"modules/machine/a-b.dkm"), Ok(()));
        assert_eq!(l.count(), 2);
        assert_eq!(&l.path(1).unwrap()[..24], b"modules/machine/a-b.dkm\0");
        assert!(l.path(2).is_none());
        // there is a path that starts like another one: different paths
        assert!(l.contains(b"modules/fx/c-d.dkm"));
        assert!(!l.contains(b"modules/fx/c-d.dk"));
        assert!(!l.contains(b"modules/fx/c-d.dkm2"));
        // nothing changes on an error
        assert_eq!(l.push(b""), Err(E_SEL_PATH));
        assert_eq!(l.push(&[b'x'; SEL_PATH]), Err(E_SEL_PATH));
        assert_eq!(l.push(b"modules/has space.dkm"), Err(E_SEL_PATH));
        assert_eq!(l.count(), 2);
    }
}

#[test]
fn the_list_holds_the_selection_ceiling_and_no_more() {
    let _l = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let _a = ScriptedArena::up();
    unsafe {
        let mut l = PathList::empty();
        for k in 0..SEL_CEIL {
            assert_eq!(l.push(name(k).as_bytes()), Ok(()), "path {k}");
        }
        assert_eq!(l.push(b"modules/fx/x-y.dkm"), Err(E_SEL_COUNT));
        assert_eq!(l.count(), SEL_CEIL);
        // the head's paths and the tail's are where the card format has them
        assert_eq!(&l.head_paths()[SEL_V1_PATHS - 1][..name(7).len()], name(7).as_bytes());
        assert_eq!(&l.path(SEL_V1_PATHS).unwrap()[..name(8).len()], name(8).as_bytes());
        assert_eq!(&l.path(SEL_CEIL - 1).unwrap()[..name(63).len()], name(63).as_bytes());
    }
}

#[test]
fn a_list_takes_its_block_from_the_top_on_the_first_path_and_gives_it_back_on_drop() {
    let _l = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let _a = ScriptedArena::up();
    unsafe {
        let before = crate::arena::stats();
        let mut l = PathList::empty();
        assert_eq!(crate::arena::stats(), before, "an empty list holds nothing");
        assert_eq!(l.head_paths(), &[[0u8; SEL_PATH]; SEL_V1_PATHS]);
        l.push(b"modules/fx/c-d.dkm").unwrap();
        let (free, _) = crate::arena::stats();
        assert!(before.0 - free >= LIST_BYTES as u32);
        drop(l);
        assert_eq!(crate::arena::stats(), before, "the arena is whole again");
    }
}

#[test]
fn no_memory_for_the_block_is_no_path() {
    let _l = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let _a = ScriptedArena::up();
    unsafe {
        let hog = crate::arena::alloc(crate::arena::stats().1);
        assert!(!hog.is_null());
        let mut l = PathList::empty();
        assert_eq!(l.push(b"modules/fx/c-d.dkm"), Err(E_NOMEM));
        assert_eq!(l.count(), 0);
        assert!(crate::arena::free(hog));
    }
}

#[test]
fn a_head_with_no_tail_is_the_list_of_its_paths() {
    let _l = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let _a = ScriptedArena::up();
    unsafe {
        let mut head = Record::empty();
        head.count = 2;
        head.paths[0][..8].copy_from_slice(b"a/b.dkm\0");
        head.paths[1][..8].copy_from_slice(b"c/d.dkm\0");
        let (list, status) = PathList::of_record(&head);
        assert_eq!((status, list.count()), (Ok(()), 2));
        assert_eq!(&list.path(1).unwrap()[..8], b"c/d.dkm\0");
        // a head that names a tail but holds fewer than a full head is not a head of this format
        let bad = head.with_tail(Some(TailRef { slot: 0, tag: 1 }));
        let (list, status) = PathList::of_record(&bad);
        assert_eq!((status, list.count()), (Err(E_FORMAT), 2));
    }
}
