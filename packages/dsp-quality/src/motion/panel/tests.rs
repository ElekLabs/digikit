use super::*;

fn course(positions: Vec<f64>) -> Course {
    Course {
        positions,
        ..Course::default()
    }
}

#[test]
fn a_resting_knob_is_not_turned() {
    assert!(turns(&course(vec![0.5; 1500])).is_empty());
}

#[test]
fn a_jump_is_a_flick_that_turns_past_the_stop() {
    let mut positions = vec![0.0; 120];
    positions.extend(vec![1.0; 600]);
    let turns = turns(&course(positions));
    assert!(turns.iter().all(|t| t.detents > 0 && t.detents <= MOST));
    assert_eq!(
        turns.iter().map(|t| t.detents).sum::<i32>(),
        RANGE_COUNTS + MOST
    );
    assert_eq!(turns[0].ms, STEP_MS * 10.0);
}

#[test]
fn a_slow_sweep_is_many_small_events() {
    let positions = (0..3000).map(|k| f64::from(k) / 2999.0).collect();
    let turns = turns(&course(positions));
    assert!(turns.len() > 100);
    assert!(
        turns[..turns.len() - 1]
            .iter()
            .all(|t| t.detents <= 2 * LEAST)
    );
}
