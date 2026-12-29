use super::*;

fn part(skip: usize, take: usize) -> Part {
    Part { skip, take }
}

#[test]
fn a_page_runs_on_into_the_next_section() {
    assert_eq!(parts([3, 0, 5], 0, 4), [part(0, 3), part(0, 0), part(0, 1)]);
    assert_eq!(parts([3, 0, 5], 4, 4), [part(3, 0), part(0, 0), part(1, 4)]);
    assert_eq!(parts([3, 0, 5], 7, 4), [part(3, 0), part(0, 0), part(4, 1)]);
    assert_eq!(parts([3, 0, 5], 9, 4), [part(3, 0), part(0, 0), part(5, 0)]);
}
