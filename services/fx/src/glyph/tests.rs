use super::*;
use std::sync::Mutex;
use std::vec::Vec;

static CALLS: Mutex<Vec<(u32, usize, i32, i32)>> = Mutex::new(Vec::new());
static LOCK: Mutex<()> = Mutex::new(());

unsafe extern "C" fn record(code: u32, glyph: *const u8, min: i32, max: i32) {
    CALLS.lock().unwrap().push((code, glyph as usize, min, max));
}

fn recorded(f: impl FnOnce()) -> Vec<(u32, usize, i32, i32)> {
    let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    CALLS.lock().unwrap().clear();
    bind_for_test(Some(record));
    f();
    bind_for_test(None);
    CALLS.lock().unwrap().clone()
}

#[test]
fn a_knob_with_a_glyph_is_registered_over_the_whole_raw_range_and_one_without_is_left_stock() {
    let calls = recorded(|| register(0x40, &[0x7000, 0, 0x7100, 0x7200], 3, 0x7f00));
    assert_eq!(
        calls,
        [(0x40, 0x7000, 0, 0x7f00), (0x42, 0x7100, 0, 0x7f00)]
    );
}

#[test]
fn a_page_gives_back_every_code_it_may_have_registered() {
    let calls = recorded(|| forget(0x40, 3));
    assert_eq!(calls, [(0x40, 0, 0, 0), (0x41, 0, 0, 0), (0x42, 0, 0, 0)]);
}
