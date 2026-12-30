use std::sync::atomic::{AtomicU32, Ordering};

/// The host of the glue: the clock, the device whose feel table it reads, no view pool.
pub struct HostedFocus {
    now: AtomicU32,
}

static HOST: HostedFocus = HostedFocus {
    now: AtomicU32::new(0),
};

impl dkrt_focus::Host for HostedFocus {
    fn now(&self) -> u32 {
        self.now.load(Ordering::SeqCst)
    }
    fn device(&self) -> u32 {
        // the feel tables of the stock roles are the same on every device for what the hosted pages declare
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

dkrt_focus::c_api!(HOST, no_mangle);

/// The block clock reading (1500 a second) the focus sees from now on.
#[no_mangle]
pub extern "C" fn dk_focus_host_set_now(blocks: u32) {
    HOST.now.store(blocks, Ordering::SeqCst);
}
