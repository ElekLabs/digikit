use super::*;

fn built(version: &str, table: &str, hash: &str) -> Built {
    Built {
        version: version.into(),
        table: table.into(),
        hash: hash.into(),
    }
}

#[test]
fn a_changed_part_fails_until_it_is_declared() {
    let first = built("0.21.7", "5.13", "a");
    let record = declare(None, &first, &Declaration::Required).unwrap();
    assert_eq!(mismatch(Some(&record), &first), None);

    let changed = built("0.21.8", "5.13", "b");
    assert!(mismatch(Some(&record), &changed).is_some());

    let optional = Declaration::Optional("a text on the safe screen".into());
    let kept = declare(Some(&record), &changed, &optional).unwrap();
    assert_eq!((kept.floor.as_str(), kept.offered.as_str()), ("0.21.7", "0.21.8"));
    assert_eq!(mismatch(Some(&kept), &changed), None);

    let raised = declare(Some(&record), &changed, &Declaration::Required).unwrap();
    assert_eq!(raised.floor, "0.21.8");
}

#[test]
fn a_new_table_version_cannot_be_optional() {
    let record = declare(None, &built("0.21.7", "5.13", "a"), &Declaration::Required).unwrap();
    let optional = Declaration::Optional("a reason".into());
    assert!(declare(Some(&record), &built("0.21.8", "5.14", "b"), &optional).is_err());
}
