//! The page dots against the stock routine's result (finding 188).
use super::*;
use std::vec::Vec;

fn drawn(current: u32, count: u32) -> Vec<[i32; 5]> {
    let mut out = Vec::new();
    dots(current, count, |a, b, c, d, e| out.push([a, b, c, d, e]));
    out
}

#[test]
fn two_pages_are_the_stock_result() {
    assert_eq!(drawn(0, 2), [[125, 29, 127, 31, 1], [126, 23, 126, 23, 1]]);
    assert_eq!(drawn(1, 2), [[126, 30, 126, 30, 1], [125, 22, 127, 24, 1]]);
}

#[test]
fn three_pages_follow_the_formula() {
    // count 3: y0 = 3 * 7 / 2 - 7 + 30 = 33, then 26 and 19
    assert_eq!(
        drawn(1, 3),
        [
            [126, 33, 126, 33, 1],
            [125, 25, 127, 27, 1],
            [126, 19, 126, 19, 1]
        ]
    );
}

#[test]
fn one_page_draws_no_dots() {
    assert!(drawn(0, 1).is_empty() && drawn(0, 0).is_empty());
}
