use super::*;

const A: &[u8] = b"modules/fx/a-x.dkm";

#[test]
fn a_removal_counts_for_the_project_that_was_open_whatever_folder_the_path_names() {
    let mut set = RemovedModules::new();
    assert!(!set.removed(1, A));
    set.remove(A);
    assert!(set.removed(1, b"a-x.dkm"));
    set.add(b"modules/a-x.dkm");
    assert!(!set.removed(1, A));
}

#[test]
fn a_question_for_another_project_empties_the_set() {
    let mut set = RemovedModules::new();
    set.removed(1, A);
    set.remove(A);
    assert!(!set.removed(2, A));
    assert!(!set.removed(1, A));
}

#[test]
fn a_removal_while_no_project_is_known_is_of_no_project() {
    let mut set = RemovedModules::new();
    set.remove(A);
    assert!(!set.removed(1, A));
}

/// The keep area after a power-off holds anything.
#[test]
fn memory_that_holds_no_set_counts_as_an_empty_one() {
    let mut set = RemovedModules::new();
    set.removed(1, A);
    set.remove(A);
    set.ids[0] ^= 1;
    assert!(!set.removed(1, A));
    set.count = u32::MAX;
    assert!(!set.removed(1, A));
}

#[test]
fn a_full_set_keeps_the_newest_removals() {
    let mut set = RemovedModules::new();
    set.removed(1, A);
    set.remove(A);
    for i in 0..REC_CEIL {
        set.remove(&[b'm', (i + 1) as u8]);
    }
    assert!(!set.removed(1, A));
    assert!(set.removed(1, &[b'm', 1]));
}

#[test]
fn memory_with_a_wrong_magic_or_of_one_repeated_byte_holds_no_removals() {
    let mut set = RemovedModules::new();
    set.removed(1, A);
    set.remove(A);
    set.magic ^= 1;
    assert!(!set.removed(1, A));
    for byte in [0x00u8, 0x5a, 0xff] {
        let word = u32::from_ne_bytes([byte; 4]);
        let mut garbage = RemovedModules {
            magic: word,
            check: word,
            project: word,
            count: word,
            ids: [word; REC_CEIL],
        };
        assert!(!garbage.removed(word, A), "{byte:#x}");
    }
}
