use super::*;

#[test]
fn a_function_in_two_groups_is_refused() {
    let a = ["f.one", "f.two"];
    let b = ["f.three", "f.two"];
    let groups = [
        CostGroup::new("tracks", "voice", &a),
        CostGroup::new("tracks", "filter", &b),
    ];
    assert_eq!(
        check_cost_groups(&groups),
        Err(CostGroupError::SharedFn {
            name: "f.two",
            first: ("tracks", "voice"),
            second: ("tracks", "filter"),
        })
    );
}

#[test]
fn a_function_twice_in_one_group_is_refused() {
    let a = ["f.one", "f.one"];
    assert!(matches!(
        check_cost_groups(&[CostGroup::new("tracks", "voice", &a)]),
        Err(CostGroupError::SharedFn { name: "f.one", .. })
    ));
}

#[test]
fn a_group_id_twice_in_a_stage_or_a_group_without_functions_is_refused() {
    let a = ["f.one"];
    let b = ["f.two"];
    let none: [&str; 0] = [];
    assert!(matches!(
        check_cost_groups(&[CostGroup::new("s", "p", &a), CostGroup::new("s", "p", &b)]),
        Err(CostGroupError::DuplicateGroup { .. })
    ));
    assert!(matches!(
        check_cost_groups(&[CostGroup::new("s", "p", &none)]),
        Err(CostGroupError::Empty { .. })
    ));
    // the same group id in another stage is another group
    assert_eq!(
        check_cost_groups(&[CostGroup::new("s", "p", &a), CostGroup::new("t", "p", &b)]),
        Ok(())
    );
}
