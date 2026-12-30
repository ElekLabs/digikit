//! The click of an effect knob, the file's half (`dkrt_svc_fx::click` holds the state): the entries the two hooks call (`hooks-click.s`), the file's `tick` that runs a queued
//! click outside the owner, and the export `dk_fx_param_set`. The page's `encoder -> parameter code` (its vtable slot 47, the call the stock list opener makes) is asked outside
//! the owner: it is a firmware call. Before `init` made the owner and after `fini` the hooks let every event pass.
use core::ptr::read_volatile;
use dkrt_svc_fx::click::{E_ARG, E_STATE};
use dkrt_svc_fx::image;
use dkrt_svc_rt::ImportCore;

/// The page's `encoder -> parameter code` function: vtable slot 47 (offset 0xbc), `i32 (view, encoder)`.
const VT_PARAM_CODE: usize = 4 * 47;

unsafe fn word(p: usize, off: usize) -> usize {
    read_volatile((p + off) as *const u32) as usize
}

/// The parameter code under encoder `enc` of the page `view`.
unsafe fn param_code(view: usize, enc: u32) -> i32 {
    let f: unsafe extern "C" fn(usize, u32) -> i32 =
        core::mem::transmute(word(word(view, 0), VT_PARAM_CODE));
    f(view, enc)
}

/// The key hook: the detector of the owner; a click asks the page for the code outside the owner, then queues the knob's action inside it.
#[no_mangle]
pub unsafe extern "C" fn dks_fx_key(view: *const u8, ev: *const u8) {
    let (code, flags) = (word(ev as usize, 0xc) as u32, word(ev as usize, 0x10) as u32);
    let asked = crate::DK_SVC_OWNER.step(
        (view as usize, code, flags),
        |fx, (view, code, flags)| fx.clicks().key(view, code, flags),
        |enc, _| enc.map(|e| param_code(view as usize, e)),
    );
    if let Some(Some(c)) = asked {
        crate::DK_SVC_OWNER.with(|fx| {
            if let Some(first) = image::param_first(&ImportCore) {
                fx.clicks().queue(first, c);
            }
        });
    }
}

/// The turn hook: a turn ends the click flow and makes a waiting press a coarse step. The encoder is `event + 0xc`, as on the machine page.
#[no_mangle]
pub unsafe extern "C" fn dks_fx_turn(view: *const u8, ev: *const u8) {
    let enc = word(ev as usize, 0xc) as u32;
    crate::DK_SVC_OWNER.with(|fx| fx.clicks().turn(view as usize, enc));
}

/// The file's tick (the UI task, once per pass; `tick =` of `service!`): the queued click runs outside the owner, so its callback may call `dk_fx_param_set`, which enters it.
pub unsafe extern "C" fn tick(_ctx: *mut u8) {
    crate::DK_SVC_OWNER.step(
        (),
        |fx, ()| fx.clicks().take_click(),
        |click, _| {
            if let Some(click) = click {
                click.run();
            }
        },
    );
}

/// `dk_fx_param_on_click` (an export of the file): the callback of a knob and its argument. The table-driven fx takes the same words from the module's parameter table
/// (`on_click` and `arg` of a parameter entry, `dkrt_svc_fx::declared`); this entry accepts the call of a module that makes it anyway, so both ways of giving a callback load.
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub unsafe extern "C" fn dk_fx_param_on_click(
    _prm: *mut u8,
    _f: Option<dkrt_sdk::api::ParamClickFn>,
    _arg: *mut u8,
) {
}

/// `dk_fx_param_set` (an export of the file): word `word` of the clicked effect to `raw` (unit * 256), from the click's callback until the page gets input again.
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub unsafe extern "C" fn dk_fx_param_set(word: u32, raw: i32) -> i32 {
    crate::DK_SVC_OWNER
        .with(|fx| match fx.clicks().target(word) {
            Ok((k, j)) => image::set_word(&ImportCore, k, j, raw, E_ARG, E_STATE),
            Err(e) => e,
        })
        .unwrap_or(E_STATE)
}
