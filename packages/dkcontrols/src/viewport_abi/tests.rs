use super::*;

fn bytes<T>(p: &T) -> *mut u8 {
    p as *const T as *mut u8
}

fn bytes_mut<T>(p: &mut T) -> *mut u8 {
    p as *mut T as *mut u8
}

fn call(vp: &mut SampleViewport, entering: u32, start: u32) -> ViewportReading {
    let input = ViewportInput {
        frames: 48_000,
        width: 95,
        start,
        end: 48_000,
        entering,
    };
    let mut out = ViewportReading::default();
    unsafe { sync(bytes_mut(vp), bytes(&input), bytes_mut(&mut out)) };
    out
}

#[test]
fn the_calls_are_the_methods_of_the_viewport() {
    let mut vp = SampleViewport::new();
    // an all-zero state is valid: the first call sets the whole view
    assert_eq!(call(&mut vp, 0, 0).window.span, 48_000);
    unsafe { zoom(bytes_mut(&mut vp), 24) };
    // synced: START leaves the view, which follows it; entered: START is brought in
    assert_eq!(call(&mut vp, 0, 6_000).window.first, 0);
    assert_eq!(call(&mut vp, 0, 6_400).window.first, 400);
    assert_eq!(call(&mut vp, 1, 40_000).window.first, 37_000);
    assert_eq!(frame(48_000, 0x7f00), 48_000);
}

#[test]
fn a_null_pointer_does_nothing() {
    let mut out = ViewportReading::default();
    let input = ViewportInput::default();
    unsafe {
        sync(core::ptr::null_mut(), bytes(&input), bytes_mut(&mut out));
        zoom(core::ptr::null_mut(), 3);
    }
    assert_eq!(out, ViewportReading::default());
}
