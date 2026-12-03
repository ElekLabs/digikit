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
