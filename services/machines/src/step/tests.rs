use super::*;

fn snap(points: &[i32]) -> Step {
    let mut s = STEP0;
    s.kind = KIND_SNAP;
    s.n = points.len() as u8;
    s.points[..points.len()].copy_from_slice(points);
    s
}

#[test]
fn a_snap_goes_to_the_next_point_each_way_and_holds_at_the_ends() {
    let s = snap(&[256, 1024, 4096]);
    let (min, max) = (0, 127 * 256);
    assert_eq!(s.next(0, 1, min, max), 256);
    assert_eq!(s.next(300, 9, min, max), 1024); // one jump per event, whatever the acceleration
    assert_eq!(s.next(1024, 1, min, max), 4096);
    assert_eq!(s.next(4096, 1, min, max), 4096);
    assert_eq!(s.next(1024, -3, min, max), 256);
    assert_eq!(s.next(256, -1, min, max), 256);
    assert_eq!(s.next(2000, 0, min, max), 2000);
}

#[test]
fn a_coarse_step_adds_one_step_per_event_and_clamps() {
    let mut s = STEP0;
    s.kind = KIND_COARSE;
    s.coarse = 12 * 256;
    assert_eq!(s.next(64 * 256, 5, 0, 127 * 256), 76 * 256);
    assert_eq!(s.next(120 * 256, 1, 0, 127 * 256), 127 * 256);
    assert_eq!(s.next(3 * 256, -1, 0, 127 * 256), 0);
}

#[test]
fn the_declarations_are_checked_against_the_range() {
    let (min, max) = (0, 127 * 256);
    assert!(snap(&[0, 256]).valid(min, max));
    assert!(!snap(&[256, 256]).valid(min, max));
    assert!(!snap(&[512, 256]).valid(min, max));
    assert!(!snap(&[128 * 256]).valid(min, max));
    assert!(!snap(&[]).valid(min, max));
    let mut c = STEP0;
    c.kind = KIND_COARSE;
    c.coarse = 0;
    assert!(!c.valid(min, max));
    c.coarse = 256;
    assert!(c.valid(min, max));
    let mut f = STEP0;
    f.kind = KIND_FN;
    assert!(!f.valid(min, max));
    f.f = 0x4000_0000;
    assert!(f.valid(min, max) && f.has_class());
    assert!(!STEP0.has_class());
}

#[test]
fn a_plain_turn_without_a_function_adds_and_clamps_and_a_func_step_ignores_the_plain_bit() {
    let mut p = STEP0;
    p.pf = 0x4000_0000;
    assert!(p.has_class() && p.has_function() && p.valid(0, 127 * 256));
    let mut c = STEP0;
    c.kind = KIND_COARSE;
    c.coarse = 12 * 256;
    unsafe {
        *core::ptr::addr_of_mut!(STEPS[1]) = c;
        assert_eq!(
            invoke(1 | PLAIN_BIT, 64 * 256, 7, 0, 127 * 256),
            64 * 256 + 7
        );
        assert_eq!(
            invoke(1 | PLAIN_BIT, 127 * 256 - 3, 7, 0, 127 * 256),
            127 * 256
        );
        assert_eq!(invoke(1, 64 * 256, 7, 0, 127 * 256), 76 * 256);
        assert_eq!(invoke(MAX_PARAM as u32 | PLAIN_BIT, 5, 7, 0, 127 * 256), 5);
        *core::ptr::addr_of_mut!(STEPS[1]) = STEP0;
    }
}
