extern crate std;

use super::{row_at, row_count, row_of, Row};
use std::vec::Vec;

const MODULES: [&str; 5] = ["a", "a", "b", "c", "c"];
fn module(i: usize) -> &'static str {
    MODULES[i]
}

#[test]
fn a_header_stands_before_each_run_of_a_module() {
    assert_eq!(row_count(5, module), 8);
    let rows: Vec<_> = (0..8).map(|r| row_at(5, module, r).unwrap()).collect();
    assert_eq!(
        rows,
        [
            Row::Header("a"),
            Row::Action(0),
            Row::Action(1),
            Row::Header("b"),
            Row::Action(2),
            Row::Header("c"),
            Row::Action(3),
            Row::Action(4)
        ]
    );
    assert_eq!(row_at(5, module, 8), None);
}

#[test]
fn the_row_of_an_action_is_the_row_that_shows_it() {
    for index in 0..5 {
        let row = row_of(5, module, index).unwrap();
        assert_eq!(row_at(5, module, row), Some(Row::Action(index)));
    }
    assert_eq!(row_of(5, module, 5), None);
}

#[test]
fn no_actions_no_rows() {
    assert_eq!(row_count(0, module), 0);
    assert_eq!(row_at(0, module, 0), None);
}
