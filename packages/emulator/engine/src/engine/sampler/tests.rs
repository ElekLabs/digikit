use super::*;

#[test]
fn reads_at_the_scheduled_steps_not_the_actual_ones() {
    let mut s = Sampler::new(vec![0x100], 10, 3, 100).unwrap();
    assert!(!s.due(99));
    assert!(s.due(100));
    // a chunk overshot the first read: the next one is still scheduled 10 after the scheduled one
    s.take(104, vec![Some(1)]);
    assert_eq!(s.next_at(), 110);
    s.take(110, vec![Some(2)]);
    s.take(125, vec![None]);
    assert!(s.done());
    assert!(!s.due(1000));
    let r = s.result();
    assert_eq!(r["samples"][0]["at"], 104);
    assert_eq!(r["samples"][2]["values"][0], Value::Null);
    assert_eq!(r["samples"].as_array().unwrap().len(), 3);
}

#[test]
fn refuses_an_empty_or_unbounded_request() {
    assert!(Sampler::new(vec![], 1, 1, 0).is_err());
    assert!(Sampler::new(vec![0], 0, 1, 0).is_err());
    assert!(Sampler::new(vec![0], 1, 0, 0).is_err());
    assert!(Sampler::new(vec![0], 1, MAX_SAMPLES + 1, 0).is_err());
}
