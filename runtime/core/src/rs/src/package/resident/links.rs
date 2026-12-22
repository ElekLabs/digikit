//! The other image modules' functions, as the resident core links them (`dkrt_abi::resident::LinkRows`): the addresses are 0 when their module is not in the image.
use super::table;
use dkrt_abi::dev_addr::DevAddr;

/// The imports another module provides, in the order of `optional::table`.
#[inline(always)]
pub(crate) fn optional() -> &'static [*const (); dkrt_sdk::OPTIONAL_COUNT] {
    &table().links.optional
}

/// `core/dsp-link` `dl_send`: its address, or 0.
#[inline(always)]
pub(crate) fn dl_send() -> DevAddr {
    DevAddr::of_code(core::hint::black_box(table().links.dl_send))
}

/// `core/dsp-link` `dl_send_win`: its address, or 0.
#[inline(always)]
pub(crate) fn dl_send_win() -> DevAddr {
    DevAddr::of_code(core::hint::black_box(table().links.dl_send_win))
}

/// `core/dsp-link` `dl_poll`: its address, or 0.
#[inline(always)]
pub(crate) fn dl_poll() -> DevAddr {
    DevAddr::of_code(core::hint::black_box(table().links.dl_poll))
}

/// `core/dyndsp`'s info table: its address, or 0.
#[inline(always)]
pub(crate) fn dyndsp_info() -> DevAddr {
    DevAddr::of_static(core::hint::black_box(table().links.dyndsp_info))
}

/// `core/dsp-link` `dl_stats_hook`: its address, or 0.
#[inline(always)]
pub(crate) fn dl_stats_hook() -> DevAddr {
    DevAddr::of_code(core::hint::black_box(table().links.dl_stats_hook))
}

/// `core/dsp-link` `dl_tick_cb_drop`: its address, or 0.
#[inline(always)]
pub(crate) fn dl_tick_cb_drop() -> DevAddr {
    DevAddr::of_code(core::hint::black_box(table().links.dl_tick_cb_drop))
}
