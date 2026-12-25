//! What is the firmware's of the effect views, for `ViewPages`: the port's addresses, the layout (`dkfw::view`) and the stock calls.
use core::mem::offset_of;
use dkfw::view::{MainScreenViewPages, ParameterPageView};
use dkrt_svc_fx::view_pages::ViewFacts;
use dkrt_svc_rt::dkrt_abi::dev_addr::DevAddr;

extern "C" {
    static fx_main_screen: u8;
    static fx_vptr_key: u8;
    static fx_vptr_send: u8;
    static fx_vptr_master: u8;
}

/// # Safety
/// `facts` is valid for one `ViewFacts`.
#[no_mangle]
pub unsafe extern "C" fn dk_fx_view_facts(facts: *mut ViewFacts) {
    // only the addresses of the externs are used, as the numbers the port file resolves them to
    let at = |p: *const u8| core::hint::black_box(DevAddr::of_static(p).get());
    facts.write(ViewFacts {
        main: at(core::ptr::addr_of!(fx_main_screen)),
        vptr: [
            at(core::ptr::addr_of!(fx_vptr_key)),
            at(core::ptr::addr_of!(fx_vptr_send)),
            at(core::ptr::addr_of!(fx_vptr_master)),
        ],
        view_at: [
            offset_of!(MainScreenViewPages, key_view) as u32,
            offset_of!(MainScreenViewPages, fx_view) as u32,
            offset_of!(MainScreenViewPages, master_view) as u32,
        ],
        begin_at: offset_of!(ParameterPageView, pages_begin) as u32,
        end_at: offset_of!(ParameterPageView, pages_end) as u32,
        cap_at: offset_of!(ParameterPageView, pages_cap) as u32,
        index_at: offset_of!(ParameterPageView, page_index) as u32,
    });
}

/// The firmware's `operator new`.
#[no_mangle]
pub extern "C" fn dk_fx_view_alloc(bytes: u32) -> u32 {
    // SAFETY: the UI task runs it
    DevAddr::of_ptr(unsafe { dkfw::mem::new(bytes) }).get()
}

/// # Safety
/// `view` is the live view of the named class; the UI task runs it.
#[no_mangle]
pub unsafe extern "C" fn dk_fx_view_set_page(master: bool, view: u32, index: u32) {
    let view = view as usize as *mut u8;
    if master {
        dkfw::page::master_set_page(view, index);
    } else {
        dkfw::page::set_page(view, index);
    }
}

/// # Safety
/// `view` is a live view; the UI task runs it.
#[no_mangle]
pub unsafe extern "C" fn dk_fx_view_invalidate(view: u32) {
    dkfw::view::invalidate(view as usize as *mut u8);
}
