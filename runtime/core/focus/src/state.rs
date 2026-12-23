use crate::chord_push::ChordPush;
use crate::Host;
use core::mem::{align_of, size_of, MaybeUninit};
use dkcontrols::Focus;

/// The version of the state layout, `DK_FOCUS_VERSION` of focus.h.
pub(crate) const VERSION: u16 = 1;

/// The state of one view's focus chain: the C `dk_focus` (focus.h), owned by the module. `dk_focus_init` writes it; every other call checks it first.
///
/// On ColdFire and wasm32 the Rust `Focus` fits the `DK_FOCUS_WORDS` words that C reserves (`FOCUS_WORDS` of dkcontrols asserts it). A 64-bit host has a larger `Focus`: its tests give the state a bigger
/// block (tests/c/focus.c).
#[repr(C)]
pub struct FocusState {
    size: u16,
    version: u16,
    /// The view the chords go to: every change of the focused component pushes its chords to the pool for this view (`ChordPush`).
    view: *mut u8,
    focus: MaybeUninit<Focus>,
}

impl FocusState {
    /// Write an empty focus for `view` at `at`.
    ///
    /// `room` is the size of the caller's struct (what its header was built with). A caller built against a smaller `dk_focus` than this runtime needs is refused before anything is written: the
    /// state would run past its struct. That is the growth rule of this struct (see focus.h): a `FOCUS_WORDS` that grows raises the `since` of every `dk_focus` import, so such a module is
    /// refused at load, and this check is the net under it.
    ///
    /// # Safety
    /// `at` is null (refused) or valid for writes of `room` bytes.
    pub(crate) unsafe fn init<H: Host>(host: &H, at: *mut FocusState, view: *mut u8, room: u32) {
        if at.is_null() || !(at as usize).is_multiple_of(align_of::<FocusState>()) {
            // ast-grep-ignore: no-raw-device-address -- the low word of a refused pointer, logged as a detail: no address is used
            host.refused("dk_focus bad ptr", at as usize as u32);
            return;
        }
        if (room as usize) < size_of::<FocusState>() {
            host.refused("dk_focus size", room);
            return;
        }
        at.write(FocusState {
            size: size_of::<FocusState>() as u16,
            version: VERSION,
            view,
            focus: MaybeUninit::new(Focus::new(&mut ChordPush::new(host, view))),
        });
    }

    /// The state at `at` when `dk_focus_init` wrote it, with the view it pushes chords to; else the refusal is logged and the result is `None`.
    ///
    /// # Safety
    /// `at` is null (refused) or points to memory the module owns for the call.
    pub(crate) unsafe fn open<'a, H: Host>(
        host: &H,
        at: *mut FocusState,
    ) -> Option<(&'a mut Focus, *mut u8)> {
        if at.is_null() || !(at as usize).is_multiple_of(align_of::<FocusState>()) {
            // ast-grep-ignore: no-raw-device-address -- the low word of a refused pointer, logged as a detail: no address is used
            host.refused("dk_focus bad ptr", at as usize as u32);
            return None;
        }
        let state = &mut *at;
        if state.size != size_of::<FocusState>() as u16 || state.version != VERSION {
            host.refused("dk_focus no init", u32::from(state.version));
            return None;
        }
        Some((state.focus.assume_init_mut(), state.view))
    }
}
