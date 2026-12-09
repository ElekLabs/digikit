//! The link to `core/dsp-link` and `core/dyndsp`: the info table and the calls into the link module (the addresses come from the resident table `resident::links`; each is 0 when the module is not in the image).

use super::{retained, DlStatus};
use crate::package::resident::links;
use core::ptr::read_volatile;
use dkrt_abi::dsp::{INFO_MAGIC, I_MAGIC};

/// The info table of `core/dyndsp`, or null.
pub(crate) unsafe fn info() -> *const u32 {
    #[cfg(test)]
    {
        return crate::package::cleanup_tests::voice_info();
    }
    #[cfg(not(test))]
    {
        let a = crate::package::resident::links::dyndsp_info();
        if a == 0 || !crate::package::resident::platform::has_dsp() {
            return core::ptr::null();
        }
        let p = a as *const u32;
        if read_volatile(p.add(I_MAGIC)) != INFO_MAGIC {
            return core::ptr::null();
        }
        p
    }
}

pub(crate) unsafe fn iw(k: usize) -> u32 {
    read_volatile(info().add(k))
}

pub(crate) unsafe fn have_link() -> bool {
    // the host tests have no `core/dsp-link` symbols: the link is there when they give a `dyndsp_info` table
    #[cfg(test)]
    {
        return !info().is_null();
    }
    #[cfg(not(test))]
    {
        links::dl_send() != 0
            && links::dl_send_win() != 0
            && links::dl_poll() != 0
            && !info().is_null()
    }
}

pub(crate) unsafe fn call_send(dst: u32, buf: *const u8, len: u32) -> i32 {
    if retained() {
        return -2;
    }
    #[cfg(test)]
    {
        return crate::package::cleanup_tests::send_image(dst, buf, len);
    }
    #[cfg(not(test))]
    {
        let f: unsafe extern "C" fn(u32, *const u8, u32) -> i32 =
            core::mem::transmute(links::dl_send());
        f(dst, buf, len)
    }
}

pub(crate) unsafe fn call_send_win(win: u32, dst: u32, buf: *const u32, len: u32) -> i32 {
    #[cfg(test)]
    {
        return crate::package::cleanup_tests::send_word(win, dst, buf, len);
    }
    #[cfg(not(test))]
    {
        let f: unsafe extern "C" fn(u32, u32, *const u32, u32) -> i32 =
            core::mem::transmute(links::dl_send_win());
        f(win, dst, buf, len)
    }
}

pub(crate) unsafe fn call_poll(s: *mut DlStatus) -> i32 {
    #[cfg(test)]
    {
        let (state, err) = crate::package::cleanup_tests::poll_state();
        (*s).state = state;
        (*s).err = err;
        return 0;
    }
    #[cfg(not(test))]
    {
        let f: unsafe extern "C" fn(*mut DlStatus) -> i32 = core::mem::transmute(links::dl_poll());
        f(s)
    }
}
