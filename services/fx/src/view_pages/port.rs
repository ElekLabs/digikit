//! Where the firmware keeps the effect views, as the port gives it.
use dkrt_abi::dev_addr::DevAddr;

/// The address of the `MainScreenView *` variable and the vptrs of the three views (`VIEWS` order). All 0 on a host: there are no views.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ViewAnchors {
    pub main: u32,
    pub vptr: [u32; 3],
}

impl ViewAnchors {
    /// The anchors of the port the file runs on.
    pub fn of_port() -> ViewAnchors {
        #[cfg(target_arch = "m68k")]
        {
            extern "C" {
                static fx_main_screen: u8;
                static fx_vptr_key: u8;
                static fx_vptr_send: u8;
                static fx_vptr_master: u8;
            }
            // SAFETY: only the addresses are used, as the numbers the port file resolves them to
            unsafe {
                let at = |p: *const u8| core::hint::black_box(DevAddr::of_static(p).get());
                ViewAnchors {
                    main: at(core::ptr::addr_of!(fx_main_screen)),
                    vptr: [
                        at(core::ptr::addr_of!(fx_vptr_key)),
                        at(core::ptr::addr_of!(fx_vptr_send)),
                        at(core::ptr::addr_of!(fx_vptr_master)),
                    ],
                }
            }
        }
        #[cfg(not(target_arch = "m68k"))]
        {
            let _ = DevAddr::of_static::<u8>;
            ViewAnchors::default()
        }
    }
}
