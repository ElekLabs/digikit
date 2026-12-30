//! The map of the made-up databases of the index's own tests.

use super::super::tests::Release;
use super::super::{Processor, Query};

#[test]
fn a_map_has_every_function_once_and_each_call_once() {
    let map = Release::new().index().code_map(Processor::Sharc).unwrap();

    assert_eq!(map.functions.len(), 6);
    let mut mapped: Vec<usize> = map
        .blocks
        .iter()
        .flat_map(|block| block.functions.clone())
        .collect();
    mapped.sort_unstable();
    assert_eq!(mapped, (0..6).collect::<Vec<_>>());
    // two sites of one call are one call; calls to or from nowhere are none
    assert_eq!(map.calls, [(0, 1), (1, 2), (2, 5)]);
    assert!(
        map.measured
            .iter()
            .any(|parameter| parameter.id == "Filter/Frequency@36")
    );
}

#[test]
fn a_text_finds_the_functions_that_the_list_finds() {
    let release = Release::new();
    let index = release.index();
    for text in ["cutoff", "0x1400", "q", "envelope"] {
        let page = index
            .list(&Query {
                text: text.into(),
                limit: 100,
                ..Query::default()
            })
            .unwrap();
        let matches = index.matches(text).unwrap();
        assert_eq!(
            matches.sharc.len() + matches.coldfire.len(),
            page.sections[1].count + page.sections[2].count,
            "{text}"
        );
    }
    assert!(index.matches("  ").unwrap().sharc.is_empty());
}
