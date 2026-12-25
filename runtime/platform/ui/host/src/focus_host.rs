//! The `dk_focus_*` functions of focus.h for the C of the tests: the real focus behind the chooser view (tests/c/chooser_driver.c runs the picker over it). A refusal is a bug of the test.
struct TestFocus;

impl dkrt_focus::Host for TestFocus {
    fn now(&self) -> u32 {
        0
    }
    fn device(&self) -> u32 {
        2
    }
    fn set_view_chords(
        &self,
        _view: *mut u8,
        _chords: *const u8,
        _count: u32,
        _modal: bool,
    ) -> i32 {
        0
    }
    fn refused(&self, what: &'static str, value: u32) {
        panic!("the focus refused: {what} {value}");
    }
}

static HOST: TestFocus = TestFocus;

dkrt_focus::c_api!(HOST, no_mangle);
