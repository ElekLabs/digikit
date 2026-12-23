//! The SHORTCUTS page of the DIGIKIT menu (C, `runtime/apps/digikit-menu`) over the shortcuts service: [`PackageLink`] is the page's [`ResidentLink`] (the resident `dkrt_service_query` and
//! `dkrt_service_command` on the provider `shortcuts`, and the names of the loaded modules), and `dksp_page_open` and `dksp_page_close` make and end the page in the module arena. The rest of
//! the `dksp_*` symbols (`dksp_page.h`) are defined by [`export_shortcuts_c_api!`](dkrt_menu_list::export_shortcuts_c_api) for this one source type.
//!
//! Only in the `package-image` build, like `menu_link`.

use crate::package::menu_link::menu_set_chords;
use crate::package::records;
use crate::package::resident::arena;
use crate::package::resident::exports as table;
use dkrt_abi::dev_addr::DevAddr;
use dkrt_abi::provider::name_hash;
use dkrt_menu_list::capi::ViewChords;
use dkrt_menu_list::shortcuts::{
    LinkError, ResidentLink, ServiceBindings, ShortcutsPage, MODULE_NAME_BYTES,
};
use dkrt_sdk::OK;

/// The provider the page asks.
const PROVIDER: &str = "shortcuts";
/// The least version of the provider: the service this runtime was built with (`[module] version` of `services/shortcuts/dks/module.toml`, written by `patchkit gen`), as `major << 16 | minor << 8 | patch`.
/// The page uses the operations of that version (`Q_LIST` of actions, `Q_CAPTURE`, the capture commands); an older service on the card is refused with `E_CONTRACT`.
const MINIMUM: u32 = dkrt_sdk::service_versions::SHORTCUTS;

/// The page's calls into the resident core.
pub(crate) struct PackageLink;

fn code(result: i32) -> Result<usize, LinkError> {
    if result < OK {
        Err(result)
    } else {
        Ok(result as usize)
    }
}

impl ResidentLink for PackageLink {
    fn query(&mut self, op: u32, request: &[u8], reply: &mut [u8]) -> Result<usize, LinkError> {
        code(unsafe {
            table::service_query(
                name_hash(PROVIDER),
                MINIMUM,
                op,
                request.as_ptr(),
                request.len() as u32,
                reply.as_mut_ptr(),
                reply.len() as u32,
            )
        })
    }

    fn command(&mut self, op: u32, request: &[u8]) -> Result<(), LinkError> {
        code(unsafe {
            table::service_command(
                name_hash(PROVIDER),
                MINIMUM,
                op,
                request.as_ptr(),
                request.len() as u32,
                core::ptr::null_mut(),
                0,
            )
        })
        .map(|_| ())
    }

    fn module_name(&self, record: u8, out: &mut [u8; MODULE_NAME_BYTES]) -> bool {
        // the service names a module by its record + 1, which is what `is_loaded` takes
        unsafe {
            if !records::is_loaded(record.wrapping_add(1)) {
                return false;
            }
            let name = &records::module(usize::from(record)).name;
            let n = name.len().min(out.len());
            out[..n].copy_from_slice(&name[..n]);
        }
        true
    }
}

type Page = ShortcutsPage<ServiceBindings<PackageLink>>;

dkrt_menu_list::export_shortcuts_c_api!(ServiceBindings<PackageLink>);

/// A new page over the service, in the module arena; NULL when the service is not up (or does not list) or the arena is full.
#[no_mangle]
pub unsafe extern "C" fn dksp_page_open(why: *mut i32) -> *mut Page {
    let refuse = |status: i32| {
        if !why.is_null() {
            *why = status;
        }
        core::ptr::null_mut()
    };
    let page = arena::alloc(core::mem::size_of::<Page>() as u32).ptr::<Page>();
    if page.is_null() {
        return refuse(0);
    }
    if page as usize % core::mem::align_of::<Page>() != 0 {
        arena::free(DevAddr::of_ptr(page as *mut u8));
        return refuse(0);
    }
    // Built in the slot: the page holds the whole list of actions, too big to pass through the UI task's stack.
    if let Err(status) = Page::init(page, |source| ServiceBindings::init(source, PackageLink)) {
        arena::free(DevAddr::of_ptr(page as *mut u8));
        return refuse(status);
    }
    page
}

/// Connects the page to its open view: the chords of its list go there, as the browser's do. NULL does nothing.
#[no_mangle]
pub unsafe extern "C" fn dksp_page_connect(page: *mut Page, view: *mut u8) {
    if !page.is_null() && !view.is_null() {
        (*page).connect(&mut ViewChords::new(view, menu_set_chords));
    }
}

/// Ends the page and gives its memory back. NULL does nothing.
#[no_mangle]
pub unsafe extern "C" fn dksp_page_close(page: *mut Page) {
    if !page.is_null() {
        core::ptr::drop_in_place(page);
        arena::free(DevAddr::of_ptr(page as *mut u8));
    }
}
