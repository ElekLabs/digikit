use super::*;

fn problems(bodies: &[&[u8]]) -> std::vec::Vec<&'static str> {
    let mut out = std::vec![];
    validate(KIND___UPPER___ITEM, bodies, &mut |p| out.push(p.what));
    out
}

#[test]
fn an_item_with_a_key_of_its_own_passes() {
    assert!(problems(&[&[0, 0, 0, 1], &[0, 0, 0, 2]]).is_empty());
}

#[test]
fn a_short_body_a_zero_key_and_a_key_twice_are_refused_each_for_its_reason() {
    assert_eq!(problems(&[&[0, 0, 1]]), [what::SIZE]);
    assert_eq!(problems(&[&[0, 0, 0, 0]]), [what::KEY]);
    assert_eq!(problems(&[&[0, 0, 0, 7], &[0, 0, 0, 7]]), [what::KEY_TWICE]);
}
