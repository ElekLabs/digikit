use super::*;

#[test]
fn a_training_takes_one_place_at_a_time() {
    let training = Training::default();
    assert!(training.begin());
    assert!(!training.begin());
    training.end();
    assert!(training.begin());
}
