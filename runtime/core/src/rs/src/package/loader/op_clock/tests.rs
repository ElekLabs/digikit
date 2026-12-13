use super::*;

#[test]
fn interleaved_operations_keep_their_own_numbers() {
    let mut c = OpClock::new();
    let (boot, job) = (c.next(), c.next());
    assert_ne!(boot, job);
    c.enter(boot);
    assert_eq!(c.current(), boot);
    // the job takes over a pass, then the boot's number is entered again
    c.enter(job);
    assert_eq!(c.current(), job);
    c.enter(boot);
    assert_eq!(c.current(), boot);
    c.leave();
    assert_eq!(c.current(), 0);
    // a number is never 0, and a later operation never reuses a live one
    assert_ne!(c.next(), 0);
}

#[test]
fn quiet_is_a_flag_of_the_running_operation() {
    let mut c = OpClock::new();
    let job = c.next();
    c.enter(job);
    assert!(!c.is_quiet());
    c.enter_quiet();
    assert!(c.is_quiet());
    assert_eq!(c.current(), job, "the operation keeps its number");
    c.leave_quiet();
    assert!(!c.is_quiet());
    c.enter_quiet();
    c.leave();
    assert!(!c.is_quiet(), "an operation that ended is not quiet");
    c.enter_quiet();
    c.enter(job);
    assert!(!c.is_quiet(), "entering an operation starts it loud");
}
