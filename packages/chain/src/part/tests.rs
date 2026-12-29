use super::*;

#[test]
fn a_function_in_two_parts_is_refused() {
    let a = ["f.one", "f.two"];
    let b = ["f.three", "f.two"];
    let parts = [
        Part::new("tracks", "voice", &a),
        Part::new("tracks", "filter", &b),
    ];
    assert_eq!(
        check_parts(&parts),
        Err(PartError::SharedFn {
            name: "f.two",
            first: ("tracks", "voice"),
            second: ("tracks", "filter"),
        })
    );
}

#[test]
fn a_function_twice_in_one_part_is_refused() {
    let a = ["f.one", "f.one"];
    assert!(matches!(
        check_parts(&[Part::new("tracks", "voice", &a)]),
        Err(PartError::SharedFn { name: "f.one", .. })
    ));
}

#[test]
fn a_part_id_twice_in_a_stage_or_a_part_without_functions_is_refused() {
    let a = ["f.one"];
    let b = ["f.two"];
    let none: [&str; 0] = [];
    assert!(matches!(
        check_parts(&[Part::new("s", "p", &a), Part::new("s", "p", &b)]),
        Err(PartError::DuplicatePart { .. })
    ));
    assert!(matches!(
        check_parts(&[Part::new("s", "p", &none)]),
        Err(PartError::Empty { .. })
    ));
    // the same part id in another stage is another part
    assert_eq!(
        check_parts(&[Part::new("s", "p", &a), Part::new("t", "p", &b)]),
        Ok(())
    );
}
