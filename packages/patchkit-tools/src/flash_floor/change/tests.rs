use super::*;

fn built(version: &str, table: &str, hash: &str) -> Built {
    Built {
        version: version.into(),
        table: table.into(),
        hash: hash.into(),
    }
}

fn first() -> FlashFloor {
    declare(None, &built("0.21.7", "5.13", "a"), &Declaration::Needed).unwrap()
}

#[test]
fn a_changed_part_fails_until_it_is_declared() {
    let record = first();
    assert_eq!(mismatch(Some(&record), &built("0.21.7", "5.13", "a")), None);
    assert!(mismatch(Some(&record), &built("0.21.8", "5.13", "b")).is_some());
}

#[test]
fn only_needed_raises_the_floor_and_only_offered_offers_a_flash() {
    let changed = built("0.21.8", "5.13", "b");
    for (declaration, floor, offered, offer) in [
        (Declaration::Needed, "0.21.8", "0.21.8", None),
        (Declaration::Offered("A fix.".into()), "0.21.7", "0.21.8", Some("A fix.")),
        (Declaration::Silent("a rename".into()), "0.21.7", "0.21.7", None),
    ] {
        let next = declare(Some(&first()), &changed, &declaration).unwrap();
        assert_eq!(
            (next.floor.as_str(), next.offered.as_str(), next.offer.as_deref()),
            (floor, offered, offer)
        );
        assert_eq!(mismatch(Some(&next), &changed), None);
    }
}

#[test]
fn a_new_table_version_is_always_needed() {
    let silent = Declaration::Silent("a reason".into());
    assert!(declare(Some(&first()), &built("0.21.8", "5.14", "b"), &silent).is_err());
}
