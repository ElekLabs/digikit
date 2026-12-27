//! What the file reads of the firmware: the routine's device address and, through core/ui's info table, the module page on top.
use super::hooks::dk_shortcuts_key;
use dkheader::name_hash;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::dev_addr::DevAddr;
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
        DevAddr::of_code(dk_shortcuts_key as *const ()).get()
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
                dkrt_abi::dev_fn!(iw(table, W_TOP_PAGE));
            // the words of the pool's `TopPage`: owner, id hash, chords, chord count, modal
            let mut page = [0u32; 5];
            if ask(page.as_mut_ptr()) == 0 {
                return None;
            }
            TopPage::from_words(page)
        }
    }
}

/// The words of core/ui's `ui_scope_info`, in the order of `runtime/platform/ui/src/rs/src/scope_info.rs`.
const W_MAGIC: usize = 0;
const W_VERSION: usize = 1;
const W_TOP_PAGE: usize = 2;
const SCOPE_MAGIC: u32 = 0x5343_4f50; // 'SCOP'
const SCOPE_VERSION: u32 = 1;
