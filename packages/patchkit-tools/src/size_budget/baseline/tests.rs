use super::*;

fn baseline(items: &[(&str, i64, &str)]) -> Baseline {
    Baseline(
        items
            .iter()
            .map(|(k, bytes, reason)| {
                let limit = Limit {
                    bytes: *bytes,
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
fn a_limit_is_the_next_step_and_one_more() {
    assert_eq!(limit_for(100_000), 98 * 1024 + 1024);
    assert_eq!(limit_for(98 * 1024), 99 * 1024);
    assert_eq!(limit_for(1000), 4 * 256 + 256);
}

#[test]
fn only_over_the_limit_and_a_new_item_fail() {
    let b = baseline(&[
        ("a", 100_000, FIRST),
        ("b", 100_000, FIRST),
        ("c", 100_000, FIRST),
    ]);
    let found = b.judge(&sizes(&[("a", 100_001), ("b", 99_000), ("d", 1)]));
    let failing: Vec<bool> = found.iter().map(Finding::fails).collect();
    assert_eq!(failing, [true, true, false], "{found:?}");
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
fn write_lowers_only_the_slack_limits() {
    let mut b = baseline(&[
        ("near", 102_400, FIRST),
        ("far", 110_592, FIRST),
        ("gone", 1, FIRST),
    ]);
    b.lower(&sizes(&[("near", 100_000), ("far", 100_000), ("new", 3)]));
    let want = baseline(&[("far", 99 * 1024, FIRST), ("near", 102_400, FIRST)]);
    assert_eq!(b, want);
}
