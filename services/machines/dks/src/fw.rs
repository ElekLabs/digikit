//! The firmware calls of the machines service file: `DkFw`, the firmware's parameter page as the service reaches it (`dkrt_abi::fw::Fw`; the page's vtable slots as
//! `RuntimeFw` did, the same offsets, and the three firmware functions through the `dkfw` crate, whose names `patchkit pack` turns into `dk_fw_` imports that the port file
//! resolves), and the entries that use it: the page's key and turn (called by the hooks), and the exports `dk_machine_param_get` and `dk_machine_param_set`. A host build has no firmware, and a firmware function that is not bound (address 0, `guard.rs`):
//! the calls are no-ops with the neutral answer.
use core::ptr::read_volatile;
use dkrt_abi::fw::Fw;
use dkrt_svc_machines::controls::click_queue::{Click, ClickQueue};
use dkrt_svc_machines::controls::held_keys::HeldKeys;
use dkrt_svc_machines::controls::parameter_access;
use dkrt_svc_machines::controls::row_gate::RowGate;
use dkrt_svc_rt::{ImportCore, Outside};

/// The firmware's parameter page. Made from the [`Outside`] token that `Owner::step` gives its `act` phase and nothing else gives, so no code inside the owner can hold one: a
/// firmware call that calls back into this service (a code hook, a setter that fires hooks) always finds the owner idle.
pub struct DkFw(());

impl DkFw {
    pub fn new(_: &Outside) -> DkFw {
        DkFw(())
    }
}

/// The firmware functions of the click flow (`cf.input.fn.key_down`, `cf.param.fn.set_value`, `cf.page.fn.view_track`) and the firmware's allocator (`cf.mem.fn.new`).
#[cfg(target_arch = "m68k")]
mod native {
    use crate::guard::call_if_bound;
    use dkrt_abi::dev_addr::DevAddr;

    /// A buffer of `bytes` from the firmware's operator new (0 when it is not bound).
    pub unsafe fn alloc(bytes: u32) -> u32 {
        call_if_bound(dkfw::mem::new as usize, 0, || {
            DevAddr::of_abi_addr(dkfw::mem::new(bytes)).get()
        })
    }

    pub unsafe fn key_down(key: u32) -> u32 {
        call_if_bound(dkfw::input::key_down as usize, 0, || {
            dkfw::input::key_down(key)
        })
    }
    pub unsafe fn set_value(obj: *const u8, code: u32, raw: i32, track: u32) {
        call_if_bound(dkfw::param::set_value as usize, (), || {
            dkfw::param::set_value(obj, code, raw, track, 1, 1, 1);
        })
    }
    pub unsafe fn view_track(track_ref: *const u8) -> u32 {
        call_if_bound(dkfw::page::view_track as usize, 0, || {
            dkfw::page::view_track(track_ref)
        })
    }
}
#[cfg(not(target_arch = "m68k"))]
mod native {
    pub unsafe fn alloc(_: u32) -> u32 {
        0
    }
    pub unsafe fn key_down(_: u32) -> u32 {
        0
    }
    pub unsafe fn set_value(_: *const u8, _: u32, _: i32, _: u32) {}
    pub unsafe fn view_track(_: *const u8) -> u32 {
        0
    }
}

/// The page's track from its track reference: a plain firmware read, for the reads a hook makes before it enters the owner.
pub(crate) unsafe fn view_track(track_ref: usize) -> u32 {
    native::view_track(track_ref as *const u8)
}

/// Vtable slots of the page (`view`) and of its parameter object.
const VT_PAGE_VALUE: usize = 0x54;
const VT_PAGE_OBJECT: usize = 0xc4;
const VT_OBJECT_VALUE: usize = 0x28;
/// The page's `encoder -> parameter code` function: vtable slot 47 (offset 0xbc), `i32 (view, encoder)`.
const VT_PARAM_CODE: usize = 4 * 47;

unsafe fn word(p: usize, off: usize) -> usize {
    read_volatile((p + off) as *const u32) as usize
}

unsafe fn vcall(obj: usize, off: usize) -> usize {
    word(word(obj, 0), off)
}

impl Fw for DkFw {
    fn mode_key_held(&self) -> bool {
        HeldKeys::new(&ImportCore, |k| unsafe { native::key_down(k) != 0 }).holds_mode()
    }
    fn leaves_turn_to_stock(&self) -> bool {
        HeldKeys::new(&ImportCore, |k| unsafe { native::key_down(k) != 0 }).leaves_turn_to_stock()
    }
    fn page_value(&self, view: usize, code: u32) -> i32 {
        unsafe {
            let f: unsafe extern "C" fn(usize, u32, i32) -> i32 =
                dkrt_abi::dev_fn!(vcall(view, VT_PAGE_VALUE) as u32);
            f(view, code, -1)
        }
    }
    fn object(&self, view: usize, code: u32, track: u32) -> usize {
        unsafe {
            let f: unsafe extern "C" fn(usize, u32, u32) -> usize =
                dkrt_abi::dev_fn!(vcall(view, VT_PAGE_OBJECT) as u32);
            f(view, code, track)
        }
    }
    fn object_value(&self, obj: usize, code: u32) -> i32 {
        unsafe {
            let f: unsafe extern "C" fn(usize, u32) -> i32 =
                dkrt_abi::dev_fn!(vcall(obj, VT_OBJECT_VALUE) as u32);
            f(obj, code)
        }
    }
    fn store(&self, obj: usize, code: u32, raw: i32, track: u32) {
        unsafe { native::set_value(obj as *const u8, code, raw, track) }
    }
    fn view_track(&self, track_ref: usize) -> u32 {
        unsafe { native::view_track(track_ref as *const u8) }
    }
    fn param_code(&self, view: usize, enc: u32) -> i32 {
        unsafe {
            let f: unsafe extern "C" fn(usize, u32) -> i32 =
                dkrt_abi::dev_fn!(vcall(view, VT_PARAM_CODE) as u32);
            f(view, enc)
        }
    }
}

/// The hook entry of the machine page's key event: the click detector of the owner. Without an owner (before `init` made it, after `fini`) the event passes.
#[no_mangle]
pub unsafe extern "C" fn dks_page_key(view: *const u8, ev: *const u8) {
    crate::source_pages::sync(view);
    page_key(DkFw::new, view, ev);
}

/// The key hook over any `Fw` made from the token (`DkFw::new` for the firmware; the host test of the file gives a fake that enters the owner, as the page's code hook does).
/// Decide inside the owner, ask the firmware outside it (the encoder's code and the page's track), act inside again.
pub unsafe fn page_key<F: Fw>(make: impl FnOnce(&Outside) -> F, view: *const u8, ev: *const u8) {
    let asked = crate::DK_SVC_OWNER.step(
        (view, ev),
        |m, (view, ev)| m.clicks().key_click(view, ev),
        |enc, out| {
            let fw = make(out);
            enc.map(|enc| {
                (
                    fw.param_code(view as usize, enc),
                    fw.view_track(ClickQueue::track_ref(view)),
                )
            })
        },
    );
    if let Some(Some((code, track))) = asked {
        crate::DK_SVC_OWNER.with(|m| m.clicks().queue_click(&ImportCore, view, code, track));
    }
}

/// The tick of the file (the UI task, once per pass; `tick =` of `service!`): the click that waits runs outside the owner, so its callback may call `dk_machine_param_get` and
/// `dk_machine_param_set`, which enter it (SHOT's open-picker reads the current slot). The owner only takes the click; before `init` and after `fini` there is none.
pub unsafe extern "C" fn tick(_ctx: *mut u8) {
    crate::playhead::tick(crate::clock::blocks());
    click_tick(|click| click.run());
}

/// The tick over any way to run the taken click (the host test of the file runs a closure for a module's callback, whose address would not fit a host pointer).
pub unsafe fn click_tick(run: impl FnOnce(Click)) {
    crate::DK_SVC_OWNER.step(
        (),
        |m, ()| m.take_click(&ImportCore),
        |click, _| {
            if let Some(click) = click {
                run(click);
            }
        },
    );
}

/// The hook entry of the machine page's turn: the turn ends the click flow (the owner), then the native handler of the page runs outside the owner, and a turn that no native page
/// consumed on a module's parameter row is stepped by the service (`row_turn`). Nonzero when one of them consumed the turn. Without an owner nothing is consumed.
#[no_mangle]
pub unsafe extern "C" fn dks_page_turn(view: *const u8, ev: *const u8) -> u32 {
    match crate::DK_SVC_OWNER.with(|m| m.clicks().page_turn_input(view, ev)) {
        Some(()) => {
            // a native page's LOCAL binding (a wave page's ZOOM) turns on every device, whichever file holds the hook
            if crate::native::turn(view, ev) != 0 {
                return 1;
            }
            row_turn(DkFw::new, view, ev) as u32
        }
        None => 0,
    }
}

/// The turn of a module's parameter row: the service steps the value by the range the module declared (`dkcontrols`, the rule on every device) and stores it through
/// the stock setter, so the stock encoder logic (which on a peer-audio device needs several counts per step) never edits a row of ours. The stock path keeps every other row, and a
/// turn with a mode key or a step key held (the stock page refuses the first and records the second as a p-lock). On a track that can hold none of our
/// machines (`RowGate::Refused`) a turn on a module's row is consumed without a store, held keys or not. The page is asked outside the owner (its code mapper may call back into the service), the range is read inside it.
/// `true` when the turn was consumed.
pub unsafe fn row_turn<F: Fw>(
    make: impl Fn(&Outside) -> F,
    view: *const u8,
    ev: *const u8,
) -> bool {
    let enc = word(ev as usize, 0xc).wrapping_sub(1) as u32;
    let counts = word(ev as usize, 0x10) as u32 as i32;
    // the coarse byte of the event (the same byte the native pages read, `native::EV_COARSE`)
    let coarse = *ev.add(0x14) != 0;
    if enc >= 8 {
        return false;
    }
    let asked = crate::DK_SVC_OWNER.step(
        (),
        |m, ()| m.has_rows(&ImportCore),
        |has, out| {
            let fw = make(out);
            if !has {
                return None;
            }
            let track = fw.view_track(ClickQueue::track_ref(view));
            let gate = RowGate::of(&ImportCore, &fw, track);
            if gate == RowGate::Stock {
                return None;
            }
            let code = u32::try_from(fw.param_code(view as usize, enc)).ok()?;
            Some((code, track, gate))
        },
    );
    let Some(Some((code, track, gate))) = asked else {
        return false;
    };
    crate::DK_SVC_OWNER
        .step(
            code,
            // a module's row is stepped here; its bound names the row whose stored word the turn is held against
            |m, code| m.row_partner(&ImportCore, code),
            |decided, out| {
                let Some(partner) = decided else {
                    return false;
                };
                // a module's row on a track that can hold none: consumed, so the stock code does not write it either
                if gate == RowGate::Refused {
                    return true;
                }
                let fw = make(out);
                let obj = fw.object(view as usize, code, track);
                if obj == 0 {
                    return false;
                }
                let now = fw.page_value(view as usize, code);
                // the partner's stored word at this moment, read as the row's own is: a bound is declared once and covers every page, so the partner need not sit on this one
                let held =
                    (partner != 0).then(|| fw.page_value(view as usize, partner) as i16 as i32);
                // the knob's motion is the owner's state: the turn runs inside it, the store outside
                let raw = crate::DK_SVC_OWNER
                    .with(|m| {
                        m.row_turn(
                            &ImportCore,
                            code,
                            enc,
                            (counts, coarse),
                            (now, held),
                            crate::clock::blocks(),
                        )
                    })
                    .flatten();
                let Some(raw) = raw else {
                    return false;
                };
                // a turn that moves nothing (no counts, or already at the end) stores nothing
                if raw != now as i16 as i32 {
                    fw.store(obj, code, raw, track);
                }
                true
            },
        )
        .unwrap_or(false)
}

/// The machine list getter (`cf.machine.hook.list.getter`, `mf_list_getter`): the firmware's getter returns a `std::vector<int>` through the pointer it was given (the hidden result of
/// the C++ call), which the caller frees with the firmware's operator delete. The hook builds the list from the rows and the stock order (`MachineList::vector`) in a buffer of the
/// firmware's allocator `cf.mem.fn.new`, and leaves the stock builder, its static vector, the sort and the copy unrun. It reads the registry words bound by `start` and needs no owner.
#[no_mangle]
pub unsafe extern "C" fn dks_list_getter(slot: u32) {
    dkrt_svc_machines::machine_list::MachineList::bound()
        .vector(&ImportCore, slot, |bytes| native::alloc(bytes));
}

/// `dk_machine_param_get` (an `[[export]]` of the file): the value of a parameter word in the flow of a click. Without an owner there is no flow (`E_STATE`).
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub unsafe extern "C" fn dk_machine_param_get(track: u32, word: u32) -> i32 {
    param_get(DkFw::new, track, word)
}

/// `dk_machine_param_set`, as `dk_machine_param_get`.
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub unsafe extern "C" fn dk_machine_param_set(track: u32, word: u32, raw: i32) -> i32 {
    param_set(DkFw::new, track, word, raw)
}

/// `dk_machine_page_set_turn_scale` (an `[[export]]` of the file): the page being drawn sets how many raw words one emitted step of the encoder `slot` is worth. Only the owner is
/// asked (no firmware call); without an owner there is no service (`E_STATE`).
///
/// # Safety
/// Called by a module on the UI task.
#[cfg_attr(target_arch = "m68k", no_mangle)]
pub unsafe extern "C" fn dk_machine_page_set_turn_scale(slot: u32, raw_per_step: u32) -> i32 {
    crate::DK_SVC_OWNER
        .with(|m| m.set_page_turn_scale(&ImportCore, slot, raw_per_step))
        .unwrap_or(parameter_access::E_STATE)
}

/// `dk_machine_param_get` over any `Fw` made from the token: the owner resolves the target, the page is read outside it.
pub unsafe fn param_get<F: Fw>(make: impl FnOnce(&Outside) -> F, track: u32, word: u32) -> i32 {
    crate::DK_SVC_OWNER
        .step(
            (track, word),
            |m, (track, word)| m.param_target(&ImportCore, track, word),
            |t, out| match t {
                Ok(t) => parameter_access::read(&make(out), &t),
                Err(e) => e,
            },
        )
        .unwrap_or(parameter_access::E_STATE)
}

/// `dk_machine_param_set` over any `Fw` made from the token, as `param_get`: the stock setter fires hooks, which find the owner idle.
pub unsafe fn param_set<F: Fw>(
    make: impl FnOnce(&Outside) -> F,
    track: u32,
    word: u32,
    raw: i32,
) -> i32 {
    crate::DK_SVC_OWNER
        .step(
            (track, word),
            |m, (track, word)| m.param_target(&ImportCore, track, word),
            |t, out| match t {
                Ok(t) => parameter_access::write(&make(out), &t, raw),
                Err(e) => e,
            },
        )
        .unwrap_or(parameter_access::E_STATE)
}
