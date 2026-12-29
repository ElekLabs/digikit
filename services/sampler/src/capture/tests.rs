use super::*;

const PC: u32 = 0x4000_1000;

fn capture(rate: u16) -> Box<Capture> {
    // SAFETY: a capture is atomics only, and zero is a value of each
    let capture: Box<Capture> = unsafe { Box::new(core::mem::zeroed()) };
    capture.reset(rate, Period::of(rate).unwrap());
    capture
}

fn nop(_: u32) -> u16 {
    0x4e71
}

#[test]
fn a_window_holds_the_samples_since_the_one_before() {
    let c = capture(1000);
    c.take(PC, 0x2000, nop);
    assert_eq!(c.close(), 1);
    c.take(PC + 2, 0x2000, nop);
    c.take(PC + 2, 0x2000, nop);
    assert_eq!(
        c.closed_bank().row(0),
        (PC, 1),
        "stays while the next one fills"
    );
    assert_eq!(c.close(), 1);
    assert_eq!(c.closed_bank().row(0), (PC + 2, 2));
    assert_eq!(c.close(), 0);
}

#[test]
fn an_idle_loop_counts_as_idle_only_below_the_interrupt_levels() {
    let c = capture(1000);
    let branch_to_self = |_| 0x60fe;
    c.take(PC, 0x2000, branch_to_self);
    c.take(PC, 0x2500, branch_to_self);
    assert_eq!(c.close(), 1);
    let counts = c.closed_bank().counts();
    assert_eq!((counts.idle, counts.handler, counts.taken), (1, 1, 2));
}

#[test]
fn an_address_outside_ram_is_never_read() {
    let c = capture(1000);
    c.take(RAM.end, 0x2000, |_| panic!("read"));
    c.take(RAM.start - 2, 0x2000, |_| panic!("read"));
    c.close();
    assert_eq!(c.closed_bank().counts().outside, 2);
}

#[test]
fn without_a_read_the_run_stops_after_the_lease() {
    let c = capture(100);
    let samples = 100 * LEASE_SECONDS;
    for _ in 1..samples {
        assert!(matches!(c.take(PC, 0x2000, nop), Next::Modulus(_)));
    }
    assert_eq!(c.take(PC, 0x2000, nop), Next::Stop);
    assert!(c.lapsed());
    assert_eq!(c.take(PC, 0x2000, nop), Next::Stop);
    c.close();
    assert_eq!(c.closed_bank().counts().taken, samples);
}

#[test]
fn a_read_renews_the_lease() {
    let c = capture(100);
    for _ in 0..3 {
        for _ in 1..100 * LEASE_SECONDS {
            c.take(PC, 0x2000, nop);
        }
        c.renew(100);
    }
    assert!(!c.lapsed());
}
