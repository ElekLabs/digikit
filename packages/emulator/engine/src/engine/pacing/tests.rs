use super::*;

#[test]
fn pacing_waits_when_ahead_steps_when_on_time_and_restarts_when_lagging() {
    let ips = 189_928_000;
    let seconds = |s: f64| Some((s * ips as f64) as u64);
    assert_eq!(pace_ahead(1.0, seconds(1.5), ips), Some(true));
    assert_eq!(pace_ahead(1.0, seconds(1.0), ips), Some(false));
    assert_eq!(pace_ahead(1.0, seconds(0.97), ips), Some(false));
    assert_eq!(pace_ahead(1.0, seconds(0.5), ips), None);
    assert_eq!(pace_ahead(1.0, None, ips), None);
}

/// The decision, driven by a clock the test owns: the runtime steps `STEP_S` of emulated time whenever the pacer says go and the clock moves on
/// whenever it says wait, so no wall time passes and no host load matters. Emulated time ends at 1x the clock: not faster, not slower.
#[test]
fn pacing_follows_the_clock_it_is_given() {
    const STEP_S: f64 = 0.01;
    let ips = 189_928_000;
    let step = (STEP_S * ips as f64) as u64;
    let (mut wall, mut executed) = (0.0_f64, 0_u64);
    // an idle host: each step costs a tenth of its emulated length; waiting moves the clock by a millisecond
    while wall < 20.0 {
        match pace_ahead(wall, Some(executed), ips) {
            Some(true) => wall += 0.001,
            Some(false) => {
                executed += step;
                wall += STEP_S / 10.0;
            }
            None => unreachable!("a runtime that keeps up never lags"),
        }
    }
    let ran = executed as f64 / ips as f64;
    assert!(
        (wall - ran).abs() <= STEP_S + 0.001,
        "ran {ran} s in {wall} s"
    );

    // a host that is slower than real time never runs ahead of the clock and falls behind, so the stretch restarts rather than catching up
    let (mut wall, mut executed) = (0.0_f64, 0_u64);
    let mut restarts = 0;
    for _ in 0..1000 {
        match pace_ahead(wall, Some(executed), ips) {
            Some(_) => {
                executed += step;
                wall += 2.0 * STEP_S;
            }
            None => {
                restarts += 1;
                (wall, executed) = (0.0, 0);
            }
        }
        assert!(
            executed as f64 / ips as f64 <= wall + STEP_S,
            "ran ahead of the clock"
        );
    }
    assert!(restarts > 0);
}
