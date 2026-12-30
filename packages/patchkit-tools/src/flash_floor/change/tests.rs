use super::*;

fn built(hash: &str) -> Built {
    Built {
        hash: hash.into(),
        images: BTreeMap::from([("dt2-1.17".to_string(), hash.to_string())]),
    }
}

fn first() -> FlashFloor {
    declare(None, &built("a"), 1, &Declaration::Needed).unwrap()
}

#[test]
fn a_changed_part_fails_until_it_is_declared() {
    let record = first();
    assert_eq!(mismatch(Some(&record), &built("a")), None);
    assert!(mismatch(Some(&record), &built("b")).is_some());
    let mut image_only = built("a");
    image_only.images.insert("dt2-1.17".into(), "moved".into());
    assert!(mismatch(Some(&record), &image_only).is_some());
}

#[test]
fn needed_raises_the_revision_also_twice_before_one_release_and_silent_does_not() {
    let needed = declare(Some(&first()), &built("b"), 1, &Declaration::Needed).unwrap();
    assert_eq!(needed.revision, 1);
    let again = declare(Some(&needed), &built("c"), 2, &Declaration::Needed).unwrap();
    assert_eq!(again.revision, 2);
    let silent = Declaration::Silent("a rename".into());
    let kept = declare(Some(&again), &built("d"), 3, &silent).unwrap();
    assert_eq!(kept.revision, 2);
    assert_eq!(mismatch(Some(&kept), &built("d")), None);
}

#[test]
fn an_image_that_cannot_be_hashed_again_is_not_dropped() {
    let mut without = built("b");
    without.images.clear();
    assert!(declare(Some(&first()), &without, 1, &Declaration::Needed).is_err());
}
