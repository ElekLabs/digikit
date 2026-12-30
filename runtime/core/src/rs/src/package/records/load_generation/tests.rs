use super::*;

/// Loads into records bump the same statics: the tests that drive the runtime take the shared lock.
fn locked() -> std::sync::MutexGuard<'static, ()> {
    crate::test_lock::LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

#[test]
fn every_placed_file_takes_a_new_generation_of_its_record_only() {
    let _g = locked();
    unsafe {
        let (a, b) = (of(2), of(3));
        bump(1);
        assert_eq!(of(2), a.wrapping_add(1));
        assert_eq!(of(3), b, "another record is untouched");
        bump(1);
        assert_eq!(of(2), a.wrapping_add(2));
    }
}

#[test]
fn an_owner_outside_the_records_has_generation_zero() {
    let _g = locked();
    unsafe {
        assert_eq!(of(0), 0);
        assert_eq!(
            of(u8::try_from(REC_MAX + 1).expect("fewer than 255 records")),
            0
        );
    }
}

#[test]
fn the_generation_wraps_after_65536_loads() {
    let _g = locked();
    unsafe {
        let g = of(4);
        for _ in 0..=u16::MAX {
            bump(3);
        }
        assert_eq!(of(4), g);
    }
}
