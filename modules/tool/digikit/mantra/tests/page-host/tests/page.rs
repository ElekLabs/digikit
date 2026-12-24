//! The device page of digikit/mantra (../../page-driver.c over the module's C) on the real `dk_focus` glue, over a host with a block clock the driver sets.
use dkrt_focus::Host;
use mantra_page_host as _;
use std::sync::atomic::{AtomicU32, Ordering};

struct PageHost {
    now: AtomicU32,
}

static HOST: PageHost = PageHost {
    now: AtomicU32::new(0),
};

impl Host for PageHost {
    fn now(&self) -> u32 {
        self.now.load(Ordering::SeqCst)
    }
    fn device(&self) -> u32 {
        // the feel tables are the same for what the page declares on every device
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
        panic!("the page's dk_focus call was refused: {what} {value}");
    }
}

dkrt_focus::c_api!(HOST, no_mangle);

#[no_mangle]
extern "C" fn test_set_now(blocks: u32) {
    HOST.now.store(blocks, Ordering::SeqCst);
}

extern "C" {
    fn mantra_page_c_run() -> i32;
}

#[test]
fn input_writes_and_what_the_page_draws() {
    assert_eq!(unsafe { mantra_page_c_run() }, 0);
}
