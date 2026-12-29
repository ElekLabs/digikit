//! The longest time left that a carried deadline may hold.

/// The longest time left that a carried deadline may hold (the longest wait of the service is `LOAD_RETRY_MS`).
pub(super) const DEADLINE_MAX_MS: u32 = 60_000;
