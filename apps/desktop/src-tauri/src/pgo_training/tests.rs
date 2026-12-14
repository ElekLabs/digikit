use super::*;

#[test]
fn a_training_takes_one_place_at_a_time() {
    let training = Training::default();
    assert!(training.begin());
    assert!(!training.begin());
    training.end();
    assert!(training.begin());
}

#[test]
fn only_a_training_target_is_run() {
    assert_eq!(arguments("both").unwrap().last().unwrap(), "both");
    assert!(arguments("x; rm -rf /").is_err());
}
