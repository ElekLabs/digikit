use core::sync::atomic::{AtomicUsize, Ordering};

pub(super) static ASKED: AtomicUsize = AtomicUsize::new(0);

/// The menu the entry was called with since the last `take`, 0 for none.
pub(crate) fn take() -> usize {
    ASKED.swap(0, Ordering::SeqCst)
}
