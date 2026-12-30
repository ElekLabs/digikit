use super::*;

#[test]
fn a_value_is_sent_when_it_changes() {
    let mut positions = vec![0.0; 150];
    positions.extend(vec![1.0; 150]);
    let course = Course {
        positions,
        ..Course::default()
    };
    let sent: Vec<(usize, u8)> = values(&course)
        .into_iter()
        .enumerate()
        .filter_map(|(ms, v)| v.map(|v| (ms, v)))
        .collect();
    assert_eq!(sent, [(0, 0), (100, 127)]);
}
