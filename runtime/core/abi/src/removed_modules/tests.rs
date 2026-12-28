use super::*;

const A: &[u8] = b"modules/fx/a-x.dkm";

/// A set that counts for project 1 and holds `A`.
fn removed_a() -> RemovedModules {
    let mut set = RemovedModules::new();
    set.open_for(1);
    set.remove(A);
    set
}

#[test]
fn a_removal_counts_for_the_open_project_whatever_folder_the_path_names() {
    let mut set = removed_a();
    assert!(set.holds(b"a-x.dkm"));
    assert!(set.add(b"modules/a-x.dkm"));
    assert!(!set.holds(A));
}

#[test]
fn only_a_change_is_told() {
    let mut set = removed_a();
    assert!(!set.open_for(1));
    assert!(!set.remove(A));
    assert!(!set.add(b"other.dkm"));
}

#[test]
fn another_project_empties_the_set() {
    let mut set = removed_a();
    assert!(set.open_for(2));
    assert!(!set.holds(A));
    set.open_for(1);
    assert!(!set.holds(A));
}

#[test]
fn a_removal_while_no_project_is_known_is_of_no_project() {
    let mut set = RemovedModules::new();
    set.remove(A);
    set.open_for(0);
    set.remove(A);
    assert!(!set.holds(A));
    set.open_for(1);
    assert!(!set.holds(A));
}

/// The keep area after a power-off holds anything.
#[test]
fn memory_with_a_wrong_sum_magic_or_count_holds_no_removals() {
    let mut set = removed_a();
    set.ids[0] ^= 1;
    assert!(!set.holds(A));
    let mut set = removed_a();
    set.magic ^= 1;
    assert!(!set.holds(A));
    set.count = u32::MAX;
    assert!(!set.holds(A));
    for byte in [0x00u8, 0x5a, 0xff] {
        let word = u32::from_ne_bytes([byte; 4]);
        let garbage = RemovedModules {
            magic: word,
            check: word,
            project: word,
            count: word,
            ids: [word; REC_CEIL],
        };
        assert!(!garbage.holds(A), "{byte:#x}");
    }
}

#[test]
fn a_full_set_keeps_the_newest_removals() {
    let mut set = removed_a();
    for i in 0..REC_CEIL {
        set.remove(&[b'm', (i + 1) as u8]);
    }
    assert!(!set.holds(A));
    assert!(set.holds(&[b'm', 1]));
}
