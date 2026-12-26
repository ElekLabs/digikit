use super::*;

/// A page shows each reason in its own words, so no two reasons share a status.
#[test]
fn each_reason_has_its_own_status() {
    let all = [
        SaveRefusal::NoProject,
        SaveRefusal::NoRoom,
        SaveRefusal::ModuleGone,
        SaveRefusal::Newer,
        SaveRefusal::ShortcutsFull,
        SaveRefusal::Store,
        SaveRefusal::DialogOpen,
        SaveRefusal::NotHere,
    ];
    for (i, a) in all.iter().enumerate() {
        assert!(a.status() < 0);
        assert!(all[..i].iter().all(|b| b.status() != a.status()));
    }
}

/// The table is in the order of the variants.
#[test]
fn a_reason_reads_its_own_entry() {
    assert_eq!(SaveRefusal::NoProject.status(), E_SET_NO_PROJECT);
    assert_eq!(SaveRefusal::NotHere.status(), E_SET_PARTIAL);
}
