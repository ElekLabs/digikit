//! The SHORTCUTS page of the DIGIKIT menu (C, `runtime/apps/digikit-menu`) over the shortcuts service: [`PackageLink`] is the page's [`ResidentLink`] (the resident `dkrt_service_query` and
//! `dkrt_service_command` on the provider `shortcuts`, and the names of the loaded modules), and `dksp_page_open` and `dksp_page_close` make and end the page in the module arena.
//! The page's stock confirm is the view's (`dk_ui_confirm` in `shortcuts_view.c`, given to `dksp_page_open`); its answer comes back through `dksp_page_answer`, and [`PageSlot`] drops one for a page that
//! is gone. The rest of the `dksp_*` symbols (`dksp_page.h`) are defined by [`export_shortcuts_c_api!`](dkrt_menu_list::export_shortcuts_c_api) for this one source type.
//!
//! Only in the `package-image` build, like `menu_link`.

use crate::package::bindings;
use crate::package::menu_link::menu_set_chords;
use crate::package::records;
use crate::package::resident::arena;
use crate::package::resident::exports as table;
use crate::package::resident::platform::PLATFORM;
use crate::package::settings::settings;
use crate::package::settings_overlay;
use core::cell::RefCell;
use core::ffi::{c_char, CStr};
use dkrt_abi::binding::TargetId;
use dkrt_abi::dev_addr::DevAddr;
use dkrt_abi::package_platform::PackagePlatform;
use dkrt_abi::provider::name_hash;
use dkrt_abi::ui_task::UiTask;
use dkrt_abi::written_stores::WrittenStores;
use dkrt_menu_list::capi::ViewChords;
use dkrt_menu_list::shortcuts::{
    LinkError, PageSlot, Refused, ResidentLink, SaveRefusal, Scope, ServiceBindings, ShortcutsPage,
    MODULE_NAME_BYTES,
};
use dkrt_sdk::OK;

/// The provider the page asks.
const PROVIDER: &str = "shortcuts";
/// The least version of the provider: the service this runtime was built with (`[module] version` of `services/shortcuts/dks/module.toml`, written by `patchkit gen`), as `major << 16 | minor << 8 | patch`.
/// The page uses the operations of that version (`Q_LIST` of actions, `Q_CAPTURE`, the capture commands); an older service on the card is refused with `E_CONTRACT`.
const MINIMUM: u32 = dkrt_sdk::service_versions::SHORTCUTS;

/// The view's confirm (`dksp_ask` of `dksp_page.h`): 0 when the question will be asked.
type Ask = unsafe extern "C" fn(*const c_char, *const c_char) -> i32;

/// The page's calls into the resident core, and the view's confirm.
pub(crate) struct PackageLink {
    ask: Ask,
}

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

    fn device_id(&self) -> u32 {
        PLATFORM.device_id()
    }

    fn confirm(&mut self, title: &CStr, text: &CStr) -> Result<(), Refused> {
        // SAFETY: the view's function, which copies both lines
        match unsafe { (self.ask)(title.as_ptr(), text.as_ptr()) } {
            0 => Ok(()),
            _ => Err(Refused),
        }
    }

    fn can_save(&self) -> bool {
        // SAFETY: the UI task. A record that is off has no room at all.
        unsafe { settings().capacity().0 != 0 }
    }

    fn has_project(&self) -> bool {
        // SAFETY: the UI task.
        unsafe { settings_overlay::loaded() }
    }

    fn rebind(
        &mut self,
        target: TargetId,
        scope: Scope,
        source: [u8; 4],
    ) -> Result<WrittenStores, SaveRefusal> {
        bindings::rebind(target, scope, source)
    }

    fn reset(&mut self, target: TargetId) -> Result<WrittenStores, SaveRefusal> {
        bindings::reset_keys(target)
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

/// The open page, for the answer of its confirm: the UI task's alone.
static OPEN: UiTask<RefCell<PageSlot<ServiceBindings<PackageLink>>>> =
    UiTask::new(RefCell::new(PageSlot::new()));

/// The number a confirm asked now is answered with.
#[no_mangle]
pub unsafe extern "C" fn dksp_page_opening() -> u32 {
    OPEN.get().borrow().opening()
}

/// The answer to the confirm asked in `opening`; 1 when a page changed. A page that is gone gets nothing.
#[no_mangle]
pub unsafe extern "C" fn dksp_page_answer(opening: u32, how: u32) -> u32 {
    u32::from(OPEN.get().borrow_mut().answer(opening, how))
}

/// A new page over the service, in the module arena; NULL when the service is not up (or does not list) or the arena is full.
#[no_mangle]
pub unsafe extern "C" fn dksp_page_open(why: *mut i32, ask: Ask) -> *mut Page {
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
    if let Err(status) = Page::init(page, |source| {
        ServiceBindings::init(source, PackageLink { ask })
    }) {
        arena::free(DevAddr::of_ptr(page as *mut u8));
        return refuse(status);
    }
    OPEN.get().borrow_mut().open(page);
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
        OPEN.get().borrow_mut().close(page);
        core::ptr::drop_in_place(page);
        arena::free(DevAddr::of_ptr(page as *mut u8));
    }
}
