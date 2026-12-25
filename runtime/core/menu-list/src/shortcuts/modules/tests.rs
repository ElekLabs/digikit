use super::{module_count, module_of, module_span};

const MODULES: [&str; 5] = ["a", "a", "b", "c", "c"];
fn module(i: usize) -> &'static str {
    MODULES[i]
}

#[test]
fn a_module_is_a_run_of_its_name() {
    assert_eq!(module_count(5, module), 3);
    assert_eq!(module_span(5, module, 0), Some(0..2));
    assert_eq!(module_span(5, module, 1), Some(2..3));
    assert_eq!(module_span(5, module, 2), Some(3..5));
    assert_eq!(module_span(5, module, 3), None);
}

#[test]
fn the_module_of_an_action_is_the_one_whose_span_holds_it() {
    for index in 0..5 {
        let k = module_of(5, module, index).unwrap();
        assert!(module_span(5, module, k).unwrap().contains(&index));
    }
    assert_eq!(module_of(5, module, 5), None);
}

#[test]
fn no_actions_no_modules() {
    assert_eq!(module_count(0, module), 0);
    assert_eq!(module_span(0, module, 0), None);
    assert_eq!(module_of(0, module, 0), None);
}
