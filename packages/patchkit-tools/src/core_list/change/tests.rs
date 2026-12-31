use super::*;

fn built(hash: &str, name: &str) -> Built {
    Built {
        hash: hash.into(),
        names: vec![name.into()],
        unnamed: vec![],
    }
}

fn first() -> CoreList {
    declare(None, &built("a", "one"), "c1", &Declaration::NeedsThisCore).unwrap()
}

fn still_runs() -> Declaration {
    Declaration::StillRuns("a rename".into())
}

#[test]
fn a_changed_part_fails_until_it_is_declared() {
    let record = first();
    assert_eq!(mismatch(Some(&record), &built("a", "one")), None);
    assert!(mismatch(Some(&record), &built("b", "one")).is_some());
    // the same inputs with another core: patchkit writes other bytes
    assert!(mismatch(Some(&record), &built("a", "two")).is_some());
}

#[test]
fn still_runs_adds_the_core_and_needs_this_core_starts_the_list_anew() {
    let added = declare(Some(&first()), &built("b", "two"), "c2", &still_runs()).unwrap();
    assert_eq!((added.cores.clone(), added.oldest.as_str()), (vec!["one".to_string(), "two".to_string()], "c1"));
    // two branches that merge build a third core: the merged list does not have it
    assert!(mismatch(Some(&added), &built("b", "three")).is_some());
    let anew = declare(Some(&added), &built("c", "three"), "c3", &Declaration::NeedsThisCore).unwrap();
    assert_eq!((anew.cores, anew.oldest.as_str()), (vec!["three".to_string()], "c3"));
}

#[test]
fn a_core_that_cannot_be_named_is_not_declared() {
    let mut missing = built("b", "two");
    missing.unnamed = vec!["dn2-1.12".into()];
    assert!(declare(Some(&first()), &missing, "c2", &still_runs()).is_err());
}
