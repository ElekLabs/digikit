use super::busy_message;

#[test]
fn the_refusal_names_the_running_job_and_how_long_it_has_run() {
    assert_eq!(
        busy_message(Some(("boot", 12.4)), "loading firmware"),
        "a job is running (boot, 12 s so far); wait for it before loading firmware"
    );
    assert_eq!(
        busy_message(Some(("card load", 3.0)), ""),
        "a job is running (card load, 3 s so far)"
    );
}
