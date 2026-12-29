use super::*;

fn baseline(items: &[(&str, i64, &str)]) -> Baseline {
    Baseline(
        items
            .iter()
            .map(|(k, max, reason)| {
                let limit = Limit {
                    max: *max,
                    reason: (*reason).into(),
                };
                ((*k).to_string(), limit)
            })
            .collect(),
    )
}

fn sizes(items: &[(&str, i64)]) -> BTreeMap<String, i64> {
    items.iter().map(|(k, n)| ((*k).to_string(), *n)).collect()
}

const FIRST: &str = "2026-12-29: first";

#[test]
fn growth_and_a_new_item_fail_shrinking_and_a_gone_item_do_not() {
    let b = baseline(&[("a", 10, FIRST), ("b", 10, FIRST), ("c", 10, FIRST)]);
    let found = b.judge(&sizes(&[("a", 11), ("b", 9), ("d", 1)]));
    let failing: Vec<bool> = found.iter().map(Finding::fails).collect();
    assert_eq!(failing, [true, false, true, false], "{found:?}");
}

#[test]
fn a_raise_needs_a_new_dated_reason() {
    let before = baseline(&[("a", 10, FIRST)]);
    assert_eq!(
        baseline(&[("a", 12, FIRST)])
            .unexplained(Some(&before))
            .len(),
        1
    );
    assert_eq!(
        baseline(&[("a", 12, "because")])
            .unexplained(Some(&before))
            .len(),
        1
    );
    let raised = baseline(&[("a", 12, "2027-01-02: the new page")]);
    assert!(raised.unexplained(Some(&before)).is_empty());
    let lowered = baseline(&[("a", 8, FIRST)]);
    assert!(lowered.unexplained(Some(&before)).is_empty());
}

#[test]
fn write_only_lowers() {
    let mut b = baseline(&[("a", 10, FIRST), ("b", 10, FIRST), ("gone", 1, FIRST)]);
    b.shrink(&sizes(&[("a", 20), ("b", 5), ("new", 3)]));
    assert_eq!(b, baseline(&[("a", 10, FIRST), ("b", 5, FIRST)]));
}
