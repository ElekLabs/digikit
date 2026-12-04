//! `dk_project_modules`: a module list longer than the summary's first page, in the open project (live image) and in another project (one read of its file).
use crate::browse::{file_full, rig_with_files};
use crate::*;
use dkrt_sdk::proto::E_AGAIN;
use dkrt_sdk::{E_NOT_FOUND, OK};
use dkrt_svc_project::engine::*;

const LISTED: usize = 12;

fn id_of(i: usize) -> Vec<u8> {
    format!("a/m{i}").into_bytes()
}

/// Slot 7 (the open project) and slot 20 both list 12 modules, a/m0 to a/m11, with the hash i + 1.
fn rig_with_long_lists() -> Rig {
    let ids: Vec<Vec<u8>> = (0..LISTED).map(id_of).collect();
    let list: Vec<(&[u8], u32)> = ids
        .iter()
        .enumerate()
        .map(|(i, id)| (id.as_slice(), i as u32 + 1))
        .collect();
    let mut r = rig_with_files();
    r.f.store
        .insert(path(7, b"SONG"), file_full(7, b"SONG", 0x77, 3, &list, &[]));
    r.f.store.insert(
        path(20, b"TWENTY"),
        file_full(20, b"TWENTY", 0x2020, 4, &list, &[]),
    );
    r.load(7);
    r.settle();
    r
}

/// The ids of one call, with its status.
fn page(r: &mut Rig, slot: u32, start: u32, max: usize) -> (i32, Vec<Vec<u8>>) {
    let mut out = vec![ProjectModule::EMPTY; max];
    let status = r.p.modules(&r.f, slot, start, &mut out);
    let n = status.max(0) as usize;
    (
        status,
        out[..n]
            .iter()
            .map(|m| m.id[..m.id_len as usize].to_vec())
            .collect(),
    )
}

#[test]
fn the_summary_holds_the_first_page_and_says_how_many_modules_there_are() {
    let mut r = rig_with_long_lists();
    let mut s = Box::new(ProjectSummary::new());
    assert_eq!(r.p.get(&r.f, 7, &mut s), OK);
    assert_eq!(
        (s.module_count as usize, s.module_total as usize),
        (8, LISTED)
    );
    assert_eq!(&s.modules[7].id[..s.modules[7].id_len as usize], b"a/m7");
}

#[test]
fn the_open_project_gives_every_module_in_pages_and_nothing_past_the_end() {
    let mut r = rig_with_long_lists();
    let mut all = vec![];
    let mut start = 0;
    loop {
        let (status, got) = page(&mut r, 7, start, 5);
        assert!(status >= 0);
        if got.is_empty() {
            break;
        }
        start += got.len() as u32;
        all.extend(got);
    }
    assert_eq!(all, (0..LISTED).map(id_of).collect::<Vec<_>>());
    assert_eq!(page(&mut r, 7, 40, 5), (0, vec![]));
    assert!(!r.p.busy(&r.job), "no read was queued");
}

#[test]
fn another_project_says_try_again_then_gives_a_page_of_its_file_and_continues_from_the_next_start()
{
    let mut r = rig_with_long_lists();
    assert_eq!(page(&mut r, 20, 0, 16).0, E_AGAIN);
    assert_eq!(
        page(&mut r, 20, 0, 16).0,
        E_AGAIN,
        "asking again does not answer early"
    );
    r.settle();
    let (status, first) = page(&mut r, 20, 0, 16);
    assert_eq!((status, first.len()), (4, 4), "one read keeps a short page");
    assert_eq!(first[3], id_of(3));
    // the next start reads the file again
    assert_eq!(page(&mut r, 20, 4, 16).0, E_AGAIN);
    r.settle();
    let (_, second) = page(&mut r, 20, 4, 16);
    assert_eq!(second, (4..8).map(id_of).collect::<Vec<_>>());
}

#[test]
fn a_slot_with_no_file_is_not_found() {
    let mut r = rig_with_long_lists();
    assert_eq!(page(&mut r, 99, 0, 4).0, E_NOT_FOUND);
}
