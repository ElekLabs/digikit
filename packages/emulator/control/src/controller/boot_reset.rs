//! Boot and soft reset: the instruction bound of a boot.

/// Most guest instructions a cold boot may take before it is called stuck.
pub(super) const BOOT_LIMIT: u64 = 3_000_000_000;
