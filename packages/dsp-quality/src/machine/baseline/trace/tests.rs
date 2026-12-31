use super::*;

fn played(level: f32) -> Trace {
    Trace {
        blocks: 2,
        peak_blocks: 2,
        budget_blocks: 2,
        outputs: vec![[level; 32]; 2],
        ..Trace::default()
    }
}

#[test]
fn a_play_over_other_words_must_give_the_output_of_the_first() {
    let mut first = played(0.5);
    first.compare(played(0.5));
    assert_eq!(first.difference, None);
    first.compare(played(0.25));
    let difference = first.difference.unwrap();
    assert!(
        difference.contains("block 0 sample 0 is 0.5 on the first play and 0.25 over other words"),
        "{difference}"
    );
}

#[test]
fn a_play_over_other_words_that_stops_leaves_rules_not_judged() {
    let mut first = played(0.5);
    first.compare(Trace {
        blocks: 1,
        health_failure: Some("block 0".into()),
        ..Trace::default()
    });
    assert_eq!(
        first.health_failure.as_deref(),
        Some("over other words in .PKBSS: block 0")
    );
    assert_eq!(
        (first.blocks, first.peak_blocks, first.budget_blocks),
        (1, 0, 0)
    );
    assert!(!first.passed() && first.difference.is_none());
}
