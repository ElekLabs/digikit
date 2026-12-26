//! The FX ROUTING row of the DIGIKIT menu, and its popups as UI SDK calls (`<dk/platform/ui.h>`): `Fx::start` takes core/ui's handle (`dk_fx_ui_attach`, in `init`), and three callbacks run the steps of
//! `dkrt_svc_fx::routing` in the UI task. `dk_ui_open`, `dk_ui_choice` and `dk_ui_toast` are optional imports of core/ui (`requires` in sdk/sdk.toml): without core/ui the loader binds them
//! to the absent stub, so the file loads and the popups do nothing (there is no DIGIKIT menu without core/ui either). A host build (the assembly test of the runtime runs the declarations of `service!`) has no SDK to link: the calls are stubs with the answer of a missing service.
use core::sync::atomic::{AtomicUsize, Ordering};
#[cfg(target_arch = "m68k")]
use dkrt_sdk::menu_row::MenuRowDef;
use dkrt_svc_fx::route_menu::{Event, Line, Step, Ui, LIST_MAX};
use dkrt_svc_rt::Post;

#[cfg(target_arch = "m68k")]
mod sys {
    use dkrt_sdk::api::UiChoiceFn;
    extern "C" {
        pub fn dk_ui_open(ctx: *mut u8, out: *mut *mut u8) -> i32;
        pub fn dk_ui_choice(
            ui: *mut u8,
            title: *const u8,
            items: *const u8,
            n: i32,
            done: Option<UiChoiceFn>,
            arg: *mut u8,
        ) -> i32;
        pub fn dk_ui_toast(ui: *mut u8, text: *const u8) -> i32;
    }
    // each import has the type the SDK declares
    const _: dkrt_sdk::api::DkUiOpenFn = dk_ui_open;
    const _: dkrt_sdk::api::DkUiToastFn = dk_ui_toast;
}

#[cfg(not(target_arch = "m68k"))]
mod sys {
    use dkrt_sdk::api::UiChoiceFn;
    const MISSING: i32 = -73;
    pub unsafe fn dk_ui_open(_: *mut u8, _: *mut *mut u8) -> i32 {
        MISSING
    }
    pub unsafe fn dk_ui_choice(
        _: *mut u8,
        _: *const u8,
        _: *const u8,
        _: i32,
        _: Option<UiChoiceFn>,
        _: *mut u8,
    ) -> i32 {
        MISSING
    }
    pub unsafe fn dk_ui_toast(_: *mut u8, _: *const u8) -> i32 {
        MISSING
    }
}

/// core/ui's handle (0: none): a full queue answers through it while the owner is busy.
static UI: AtomicUsize = AtomicUsize::new(0);

/// The UI of the steps: core/ui's handle. A `Line` is NUL terminated and cut to what the popup shows, and the popup copies the text.
struct DkUi(*mut u8);

impl Ui for DkUi {
    fn choice(&mut self, title: &Line, items: &[Line], step: Step) -> bool {
        let ptrs: [*const u8; LIST_MAX] =
            core::array::from_fn(|i| items.get(i).map_or(core::ptr::null(), Line::as_ptr));
        let done: unsafe extern "C" fn(*mut u8, i32) = match step {
            Step::Effect => effect_done,
            Step::Route => route_done,
        };
        // SAFETY: the UI task; `ptrs` holds `items.len()` pointers to NUL terminated texts
        let r = unsafe {
            sys::dk_ui_choice(
                self.0,
                title.as_ptr(),
                ptrs.as_ptr().cast(),
                items.len().min(LIST_MAX) as i32,
                Some(done),
                core::ptr::null_mut(),
            )
        };
        r == 0
    }

    fn toast(&mut self, text: &Line) {
        // SAFETY: the text is NUL terminated; the result changes nothing for the service
        unsafe {
            sys::dk_ui_toast(self.0, text.as_ptr());
        }
    }
}

/// What the runtime shows for a refused hand-over of a step: a full queue is a toast, never silence.
pub fn refusal(post: Post) -> Option<&'static str> {
    (post == Post::Full).then_some("BUSY: TRY AGAIN")
}

/// Hand `event` to the owner: it runs at once, or after the call of the service that is running (`Reentry`). A full queue says so.
pub fn submit(event: Event) -> Post {
    let post = crate::DK_SVC_OWNER.post(event);
    if let Some(text) = refusal(post) {
        DkUi(UI.load(Ordering::Relaxed) as *mut u8).toast(&Line::of(text));
    }
    post
}

/// The steps' UI for the owner's `Reentry::apply` (`route_menu::apply`).
///
/// # Safety
///
/// `ui` is the handle `dk_fx_ui_attach` returned; `title` points to a `Line`, `items` to `n` lines, all valid for the call.
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub unsafe extern "C" fn dk_fx_ui_choice(
    ui: usize,
    title: *const Line,
    items: *const Line,
    n: usize,
    step: u32,
) -> bool {
    let step = if step == 0 { Step::Effect } else { Step::Route };
    DkUi(ui as *mut u8).choice(&*title, core::slice::from_raw_parts(items, n), step)
}

/// `dk_fx_ui_toast`: an export of the service file.
///
/// # Safety
///
/// `ui` is the handle `dk_fx_ui_attach` returned; `text` points to a `Line` valid for the call.
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub unsafe extern "C" fn dk_fx_ui_toast(ui: usize, text: *const Line) {
    DkUi(ui as *mut u8).toast(&*text)
}

#[cfg(target_arch = "m68k")]
unsafe extern "C" fn routing_open(_: *mut core::ffi::c_void) {
    submit(Event::List);
}

unsafe extern "C" fn effect_done(_: *mut u8, index: i32) {
    submit(Event::Effect(index as u8));
}

unsafe extern "C" fn route_done(_: *mut u8, index: i32) {
    submit(Event::Route(index as u8));
}

/// core/ui's handle for the popups, from `Fx::start` in `init`: 0 when the image has no core/ui. Kept here for `submit`, its one owner.
///
/// # Safety
///
/// Call it from `init` only, where the loader's context for the core's UI table is current.
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub unsafe extern "C" fn dk_fx_ui_attach() -> usize {
    let mut ui: *mut u8 = core::ptr::null_mut();
    if sys::dk_ui_open(dkrt_svc_rt::init_ctx(), &mut ui) != 0 {
        return 0;
    }
    UI.store(ui as usize, Ordering::Relaxed);
    ui as usize
}

/// The row FX ROUTING of the DIGIKIT menu (`<dk/platform/menu_row.h>`): the packer exports it and the runtime publishes it with the file.
#[cfg(target_arch = "m68k")]
#[no_mangle]
#[used]
pub static dk_module_menu_row: MenuRowDef = MenuRowDef::of_service(routing_open, c"FX ROUTING");
