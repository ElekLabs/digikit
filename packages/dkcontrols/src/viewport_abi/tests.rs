use super::*;

fn bytes<T>(p: &T) -> *mut u8 {
    p as *const T as *mut u8
}

fn bytes_mut<T>(p: &mut T) -> *mut u8 {
    p as *mut T as *mut u8
}

fn input(start: u32) -> ViewportInput {
    ViewportInput {
        frames: 48_000,
        width: 95,
        start,
        end: 48_000,
    }
}

fn sync_at(vp: &mut SampleViewport, start: u32) -> ViewportReading {
    let mut out = ViewportReading::default();
    assert_eq!(
        unsafe { sync(bytes_mut(vp), bytes(&input(start)), bytes_mut(&mut out)) },
        0
    );
    out
}

fn inited() -> SampleViewport {
    let mut vp = SampleViewport::new();
    // the state of C memory: all zero, then init
    unsafe { core::ptr::write_bytes(bytes_mut(&mut vp), 0, 32) };
    assert_eq!(unsafe { init(bytes_mut(&mut vp)) }, 0);
    vp
}

#[test]
fn the_calls_are_the_methods_of_the_viewport() {
    let mut vp = inited();
    assert_eq!(sync_at(&mut vp, 0).window.span, 48_000);
    assert_eq!(unsafe { zoom(bytes_mut(&mut vp), 24) }, 0);
    // synced: START leaves the view, which follows it; entered: START is brought in
    assert_eq!(sync_at(&mut vp, 6_000).window.first, 0);
    assert_eq!(sync_at(&mut vp, 6_400).window.first, 400);
    assert_eq!(
        unsafe { enter(bytes_mut(&mut vp), bytes(&input(40_000))) },
        0
    );
    assert_eq!(sync_at(&mut vp, 40_000).window.first, 37_000);
    assert_eq!(frame_of_word(48_000, 0x7f00), 48_000);
}

#[test]
fn init_is_idempotent_and_writes_the_header() {
    let mut vp = inited();
    let first = vp;
    assert_eq!(unsafe { init(bytes_mut(&mut vp)) }, 0);
    assert_eq!(vp, first);
    assert_eq!(vp.check(), Ok(()));
}

#[test]
fn a_state_that_was_not_initialised_is_refused_and_changes_nothing() {
    let mut zero = [0u32; 8];
    let mut out = ViewportReading {
        ratio_q8: 9,
        ..ViewportReading::default()
    };
    let i = input(0);
    unsafe {
        assert_eq!(
            sync(bytes_mut(&mut zero), bytes(&i), bytes_mut(&mut out)),
            -2
        );
        assert_eq!(enter(bytes_mut(&mut zero), bytes(&i)), -2);
        assert_eq!(zoom(bytes_mut(&mut zero), 3), -2);
    }
    assert_eq!(zero, [0; 8]);
    assert_eq!(
        out,
        ViewportReading::default(),
        "the caller reads no stale view"
    );
}

#[test]
fn a_newer_version_is_refused() {
    let mut words = [0u32; 8];
    unsafe { init(words.as_mut_ptr() as *mut u8) };
    // the header is the first four bytes: size, then version (u16 each, in the struct's memory order)
    let header = unsafe { &mut *(words.as_mut_ptr() as *mut [u16; 2]) };
    header[1] = crate::STATE_VERSION + 1;
    let before = words;
    let mut out = ViewportReading::default();
    let i = input(0);
    assert_eq!(
        unsafe {
            sync(
                words.as_mut_ptr() as *mut u8,
                bytes(&i),
                bytes_mut(&mut out),
            )
        },
        -3
    );
    assert_eq!(words, before);
}

#[test]
fn a_null_pointer_is_refused() {
    let mut out = ViewportReading::default();
    let i = ViewportInput::default();
    let mut vp = inited();
    unsafe {
        assert_eq!(init(core::ptr::null_mut()), -1);
        assert_eq!(
            sync(core::ptr::null_mut(), bytes(&i), bytes_mut(&mut out)),
            -1
        );
        assert_eq!(
            sync(bytes_mut(&mut vp), core::ptr::null(), bytes_mut(&mut out)),
            -1
        );
        assert_eq!(
            sync(bytes_mut(&mut vp), bytes(&i), core::ptr::null_mut()),
            -1
        );
        assert_eq!(enter(bytes_mut(&mut vp), core::ptr::null()), -1);
        assert_eq!(zoom(core::ptr::null_mut(), 3), -1);
    }
    assert_eq!(out, ViewportReading::default());
}
