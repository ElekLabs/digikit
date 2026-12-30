use super::*;

#[test]
fn a_hold_a_client_left_is_released_when_it_goes() {
    let mut hold = MirrorHold::default();
    let asked = hold.asked("card.mirror_hold", &json!({"hold": true}));
    assert_eq!(asked, Some(true));
    hold.set(true);
    let mut calls = Vec::new();
    hold.release(|m, p| calls.push((m.to_string(), p)));
    assert_eq!(
        calls,
        vec![("card.mirror_hold".to_string(), json!({"hold": false}))]
    );
}

#[test]
fn a_client_that_released_its_hold_or_never_held_calls_nothing() {
    let mut hold = MirrorHold::default();
    assert_eq!(hold.asked("status", &json!({})), None);
    hold.set(true);
    hold.set(false);
    hold.release(|_, _| panic!("nothing to release"));
    MirrorHold::default().release(|_, _| panic!("nothing to release"));
}
