//! What the file reads of the firmware: the routine's device address, through core/ui's info table the module page on top, and whether the main page is on top. It also holds
//! the cell of the key mode.
use super::hooks::dk_shortcuts_key;
use dkheader::name_hash;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::dev_addr::DevAddr;
use dkrt_abi::mem::iw;
use dkrt_abi::shared::Shared;
use dkrt_svc_shortcuts::chords::KeyMode;
use dkrt_svc_shortcuts::page::TopPage;
use dkrt_svc_shortcuts::shortcuts::Shortcuts;
use dkrt_svc_shortcuts::subscription::KeyRoutine;

/// The owner object of the service file: the service over this file's key routine.
pub type Owner = Shortcuts<FileRoutine>;

/// The key mode that is on (`.bss`: all zero is no mode).
pub static DK_MODE: Shared<KeyMode> = Shared::new(KeyMode::new());

#[cfg(target_arch = "m68k")]
extern "C" {
    fn shortcuts_brain() -> u32;
    /// The vtables of `HelpBubbleView` and `ParameterPageView`.
    static shortcuts_cover_vptr: u8;
    static shortcuts_page_vptr: u8;
    /// The vtables of the control blocks of `ConfirmWindow` and `MultiChoiceWindow`: each stands before its window.
    static shortcuts_confirm_block_vptr: u8;
    static shortcuts_choice_block_vptr: u8;
    fn shortcuts_key_down(key: u32) -> u32;
}

/// The bytes of a `make_shared` block before its object.
#[cfg(target_arch = "m68k")]
const CONTROL_BLOCK_BYTES: u32 = 0x10;

/// Whether a question of the firmware is on top: a window that asks YES or NO, or one of several choices.
fn question_on_top<C: CoreApi>(core: &C) -> bool {
    #[cfg(target_arch = "m68k")]
    {
        let Some(p) = dkrt_abi::platform::DeviceProfile::by_id(core.device_id()) else {
            return false;
        };
        let words = dkrt_view_stack::DdrWords::new(p.ddr_base, p.ddr_bytes);
        // SAFETY: a getter of the firmware's Brain and the vtables of three stock classes, resolved by the port file; in the UI task
        unsafe {
            let cover = DevAddr::of_static(&shortcuts_cover_vptr).get();
            let view = dkrt_view_stack::view_below_cover(shortcuts_brain(), &words, cover);
            let block = view.wrapping_sub(CONTROL_BLOCK_BYTES);
            let class = dkrt_view_stack::Words::word_or_zero(&words, block);
            view != 0
                && [
                    DevAddr::of_static(&shortcuts_confirm_block_vptr).get(),
                    DevAddr::of_static(&shortcuts_choice_block_vptr).get(),
                ]
                .contains(&class)
        }
    }
    #[cfg(not(target_arch = "m68k"))]
    {
        let _ = core;
        false
    }
}

/// The file's key function as the address the service puts in the table `key_subscribers`.
pub struct FileRoutine;

impl KeyRoutine for FileRoutine {
    fn address() -> u32 {
        DevAddr::of_code(dk_shortcuts_key as *const ()).get()
    }

    fn mode() -> &'static Shared<KeyMode> {
        &DK_MODE
    }

    fn key_down<C: CoreApi>(_core: &C, id: u32) -> bool {
        #[cfg(target_arch = "m68k")]
        // SAFETY: the stock key state by the firmware's key id
        return unsafe { shortcuts_key_down(id) } & 0xff != 0;
        #[cfg(not(target_arch = "m68k"))]
        {
            let _ = id;
            false
        }
    }

    fn main_page<C: CoreApi>(core: &C) -> bool {
        #[cfg(target_arch = "m68k")]
        {
            let Some(p) = dkrt_abi::platform::DeviceProfile::by_id(core.device_id()) else {
                return false;
            };
            let words = dkrt_view_stack::DdrWords::new(p.ddr_base, p.ddr_bytes);
            // SAFETY: a getter of the firmware's Brain and the vtables of two stock classes, resolved by the port file; in the UI task
            unsafe {
                let cover = DevAddr::of_static(&shortcuts_cover_vptr).get();
                let page = DevAddr::of_static(&shortcuts_page_vptr).get();
                dkrt_view_stack::view_under(shortcuts_brain(), &words, cover, page) != 0
            }
        }
        #[cfg(not(target_arch = "m68k"))]
        {
            let _ = core;
            false
        }
    }

    fn top_page<C: CoreApi>(core: &C) -> Option<TopPage> {
        module_page(core).or_else(|| question_on_top(core).then_some(TopPage::QUESTION))
    }
}

/// The module page on top, as core/ui answers it.
fn module_page<C: CoreApi>(core: &C) -> Option<TopPage> {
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

/// The words of core/ui's `ui_scope_info`, in the order of `runtime/platform/ui/src/rs/src/scope_info.rs`.
const W_MAGIC: usize = 0;
const W_VERSION: usize = 1;
const W_TOP_PAGE: usize = 2;
const SCOPE_MAGIC: u32 = 0x5343_4f50; // 'SCOP'
const SCOPE_VERSION: u32 = 1;
