use super::*;

#[test]
fn a_take_gives_the_latest_value_once_and_a_dead_slot_gives_none() {
    let values = Values::new();
    assert_eq!(values.take(1), None);
    values.put(1, 5);
    values.put(1, 7);
    assert_eq!(values.take(1), Some(7));
    assert_eq!(values.take(1), None);
    values.put(1, 7);
    assert_eq!(values.take(1), Some(7), "the same value again is a put");
    values.put(1, 9);
    values.end(1);
    assert_eq!(values.take(1), None);
}

#[test]
fn a_put_between_the_steps_of_a_take_is_not_lost() {
    let values = Values::new();
    values.put(0, 10);
    let first = values.take_past(0, || values.put(0, 20));
    assert_eq!(first, Some(20));
    assert_eq!(values.take(0), Some(20));
    assert_eq!(values.take(0), None);
}

#[test]
fn the_count_of_puts_may_wrap() {
    let values = Values::new();
    for value in 0..70_000 {
        values.put(2, value);
        assert_eq!(values.take(2), Some(value));
    }
}
