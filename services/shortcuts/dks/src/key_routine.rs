//! The key routine of the service: the one function it subscribes to the platform's key walk (`core/input`, the shared table `key_subscribers`). The walker calls it as `uint32_t f(void *vc, const void *ev)` in
//! the UI task, for every key event of the panel, before any view.
use core::ffi::c_void;
use dkheader::name_hash;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::mem::iw;
use dkrt_svc_shortcuts::page::TopPage;
use dkrt_svc_shortcuts::shortcuts::Shortcuts;
use dkrt_svc_shortcuts::subscription::KeyRoutine;

/// The owner object of the service file: the service over this file's key routine.
pub type Owner = Shortcuts<FileRoutine>;

/// The file's key function as the address the service puts in the table `key_subscribers`.
pub struct FileRoutine;

impl KeyRoutine for FileRoutine {
    fn address() -> u32 {
        dk_shortcuts_key as *const () as usize as u32
    }

    fn top_page<C: CoreApi>(core: &C) -> Option<TopPage> {
        // SAFETY: the info table of core/ui is link-time constants (`ui_scope_info`, runtime/platform/ui/src/rs/src/scope_info.rs: magic, version, `top_page`); the magic and the version are checked before its function is
        // called, in the UI task, which is the task of the key walker and the only one that calls the pool.
        unsafe {
            let table = core.info(name_hash("ui_scope_info"));
            if table.is_null()
                || iw(table, W_MAGIC) != SCOPE_MAGIC
                || iw(table, W_VERSION) < SCOPE_VERSION
            {
                return None;
            }
            let ask: unsafe extern "C" fn(*mut u32) -> i32 =
                core::mem::transmute(iw(table, W_TOP_PAGE) as usize);
            // the words of the pool's `TopPage`: owner, id hash, chords, chord count, modal
            let mut page = [0u32; 5];
            if ask(page.as_mut_ptr()) == 0 {
                return None;
            }
            Some(TopPage::new(
                page[0] as u8,
                page[1],
                page[2],
                page[3],
                page[4] != 0,
            ))
        }
    }
}

/// The words of core/ui's `ui_scope_info`, in the order of `runtime/platform/ui/src/rs/src/scope_info.rs`.
const W_MAGIC: usize = 0;
const W_VERSION: usize = 1;
const W_TOP_PAGE: usize = 2;
const SCOPE_MAGIC: u32 = 0x5343_4f50; // 'SCOP'
const SCOPE_VERSION: u32 = 1;

/// The words of the firmware's `KeyEvent` that the routine reads: the key code at +0xc and the flags at +0x10 (ports/fw/input.toml, `cf.input.site.key_event_walk`).
const KEY_CODE_WORD: usize = 3;
const KEY_FLAGS_WORD: usize = 4;

/// What the routine answers: 1 when a shortcut took the event (the walker stops there and returns 1 to its caller, so no later subscriber and no view sees it), 0 when the event goes on. It runs
/// no module code: the calls of `on` and `off` are queued and the UI pass makes them.
///
/// # Safety
/// Runs in the UI task, inside the key walker: `ev` points at the firmware's `KeyEvent`.
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub unsafe extern "C" fn dk_shortcuts_key(_vc: *mut c_void, ev: *const c_void) -> u32 {
    use dkrt_svc_shortcuts::shortcuts::Verdict;
    let words = ev as *const u32;
    let (code, flags) = (
        words.add(KEY_CODE_WORD).read(),
        words.add(KEY_FLAGS_WORD).read(),
    );
    // no owner (before `init` finished or after `fini`), or a call of the service is running already (a module's callback that reaches the key walker): the event goes on and the service
    // never sees the key; the second case is counted in `DK_SVC_OWNER.refused()`.
    match crate::DK_SVC_OWNER.with(|s| s.dispatch(&dkrt_svc_rt::ImportCore, code, flags)) {
        Some(Verdict::Swallow) => 1,
        _ => 0,
    }
}
