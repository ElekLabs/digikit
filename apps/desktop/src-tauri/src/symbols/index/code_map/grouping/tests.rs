use super::{BLOCK_MAX, Member, NEAR_MAX, group};

/// Members at 0x10, 0x20, …: a name with `::` or `.` is a symbol, `?` marks an observed one.
fn members<'a>(names: &[&'a str]) -> Vec<Member<'a>> {
    names
        .iter()
        .enumerate()
        .map(|(at, name)| {
            let observed = name.starts_with('?');
            let name = name.trim_start_matches('?');
            Member {
                entry: 0x10 * (at as i64 + 1),
                name: Some(name).filter(|name| !name.is_empty()),
                name_source: (!name.is_empty()).then_some(if observed {
                    "observed"
                } else {
                    "symbol"
                }),
                sure: !observed,
            }
        })
        .collect()
}

fn blocks(names: &[&str], calls: &[(usize, usize)]) -> Vec<(String, Vec<usize>)> {
    group(&members(names), calls)
        .into_iter()
        .map(|block| (block.name, block.functions))
        .collect()
}

#[test]
fn a_class_is_a_block_with_the_helpers_that_only_it_uses() {
    let names = [
        "", "Card::a", "Card::b", "Card::c", "Card::d", "Card::e", "Card::f", "", "", "",
    ];
    // 0 and 7 are tied to the class alone; 8 is tied to the class and to 9
    let calls = [(1, 0), (2, 7), (3, 8), (9, 8)];

    assert_eq!(
        blocks(&names, &calls),
        [
            ("Card".to_string(), vec![0, 1, 2, 3, 4, 5, 6, 7]),
            ("near 90".to_string(), vec![8, 9]),
        ]
    );
}

#[test]
fn calls_join_the_rest_and_the_most_called_fact_names_it() {
    let names = ["a.b.first", "a.b.hub", "?guessed", "", "x", "y", "z", "w"];
    let calls = [(0, 1), (2, 1), (3, 1), (4, 5), (5, 6), (6, 7)];

    assert_eq!(
        blocks(&names, &calls),
        [
            ("around hub".to_string(), vec![0, 1, 2, 3]),
            ("around y".to_string(), vec![4, 5, 6, 7]),
        ]
    );
}

#[test]
fn a_block_that_no_fact_names_is_named_after_its_address() {
    let names = ["?one", "?two", "", ""];
    assert_eq!(
        blocks(&names, &[(0, 1), (1, 2), (2, 3)]),
        [("near 10".to_string(), vec![0, 1, 2, 3])]
    );
}

#[test]
fn what_calls_say_nothing_about_goes_by_address_in_runs_of_a_limit() {
    let names = vec![""; NEAR_MAX + 2];
    let found = blocks(&names, &[]);
    let sizes: Vec<usize> = found.iter().map(|block| block.1.len()).collect();
    assert_eq!(sizes, [NEAR_MAX, 2]);

    let mut apart = members(&["", ""]);
    apart[1].entry = 0x20_0000;
    assert_eq!(group(&apart, &[]).len(), 2);
}

#[test]
fn calls_never_make_a_block_over_the_limit_and_the_result_does_not_change() {
    let count = BLOCK_MAX * 3;
    let names = vec![""; count];
    let calls: Vec<(usize, usize)> = (1..count).map(|at| (at - 1, at)).collect();

    let found = blocks(&names, &calls);

    assert!(found.iter().all(|block| block.1.len() <= BLOCK_MAX));
    assert_eq!(
        found.iter().map(|block| block.1.len()).sum::<usize>(),
        count
    );
    assert_eq!(found, blocks(&names, &calls));
}

#[test]
fn two_blocks_of_one_name_are_told_apart() {
    let names = ["same", "", "", "", "same", "", "", ""];
    let calls = [(0, 1), (0, 2), (0, 3), (4, 5), (4, 6), (4, 7)];
    let found = blocks(&names, &calls);
    assert_eq!(found[0].0, "around same · 10");
    assert_eq!(found[1].0, "around same · 50");
}
