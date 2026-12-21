//! The C boundary of the SHORTCUTS page (`runtime/apps/digikit-menu/src/dksp_page.h` declares it): plain functions over a [`ShortcutsPage`] that C holds as an opaque pointer, and [`export_c_api!`], which
//! defines the `dksp_*` symbols for the one source type of the one place that links the page (the stories now, the system package later).

use super::{BindingSource, Mark, PageAction, Prompt, RowView, ShortcutsPage};
use dkcontrols::control_event;

/// The text of a row as C draws it: fixed arrays of NUL-ended upper case text, cut to fit (`dksp_row` of the header).
#[repr(C)]
pub struct CRow {
    /// 0 a module header, 1 an action.
    pub kind: u8,
    /// The marks as bits of [`mark_bit`].
    pub marks: u8,
    /// A header's module or an action's label.
    pub name: [u8; 40],
    /// An action's keys.
    pub keys: [u8; 24],
    /// The first mark's word (what a short row shows).
    pub tag: [u8; 8],
    /// Every mark's word, separated by spaces (what the cursor's block shows).
    pub marks_text: [u8; 40],
    /// The module that holds the keys when the row clashes; empty otherwise.
    pub winner: [u8; 24],
}

/// What the prompt over the list says (`dksp_prompt` of the header).
#[repr(C)]
pub struct CPrompt {
    /// 0 none, 1 capturing.
    pub kind: u8,
    /// Capturing: the action's label.
    pub text: [u8; 40],
}

/// What the page answers to `dksp_page_input` (`DKSP_INPUT_*` of the header).
pub mod input_result {
    pub const UNHANDLED: u32 = 0;
    pub const CONSUMED: u32 = 1;
    pub const MOVED: u32 = 2;
    pub const CHANGED: u32 = 3;
    pub const CLOSE: u32 = 4;
}

/// The bit of a mark in `CRow::marks` (`DKSP_MARK_*` of the header).
pub const fn mark_bit(mark: Mark) -> u8 {
    match mark {
        Mark::Clash => 1,
        Mark::Stock => 2,
        Mark::Changed => 4,
        Mark::PageOnly => 8,
    }
}

/// `text` in upper case into `out`, NUL-ended and cut to fit; the rest of `out` is zero.
fn put(out: &mut [u8], text: &str) {
    out.fill(0);
    let room = out.len() - 1;
    for (slot, b) in out[..room].iter_mut().zip(text.bytes()) {
        *slot = b.to_ascii_uppercase();
    }
}

fn put_marks(out: &mut [u8], marks: &super::Marks) {
    out.fill(0);
    let room = out.len() - 1;
    let mut at = 0;
    for mark in marks.iter() {
        for text in [if at > 0 { " " } else { "" }, mark.word()] {
            for b in text.bytes() {
                if at < room {
                    out[at] = b;
                    at += 1;
                }
            }
        }
    }
}

/// Row `row` of the page for C; false past the last row.
pub fn row<S: BindingSource>(page: &ShortcutsPage<S>, row: u32, out: &mut CRow) -> bool {
    let Some(view) = page.row(row as usize) else {
        return false;
    };
    out.name.fill(0);
    out.keys.fill(0);
    out.tag.fill(0);
    out.marks_text.fill(0);
    out.winner.fill(0);
    out.marks = 0;
    match view {
        RowView::Header { module } => {
            out.kind = 0;
            put(&mut out.name, module);
        }
        RowView::Action { row, keys, marks } => {
            out.kind = 1;
            put(&mut out.name, row.label);
            put(&mut out.keys, keys.as_str());
            if let Some(first) = marks.first() {
                put(&mut out.tag, first.word());
            }
            put_marks(&mut out.marks_text, &marks);
            put(&mut out.winner, row.clashed_by.unwrap_or(""));
            out.marks = marks.iter().fold(0, |bits, m| bits | mark_bit(m));
        }
    }
    true
}

/// The prompt for C.
pub fn prompt<S: BindingSource>(page: &ShortcutsPage<S>, out: &mut CPrompt) {
    out.text.fill(0);
    match page.prompt() {
        Prompt::None => out.kind = 0,
        Prompt::Capturing { label } => {
            out.kind = 1;
            put(&mut out.text, label);
        }
    }
}

/// One `dk_input_event` (the fields of the SDK's header) at the block clock reading `now`; the answer is `DKSP_INPUT_*`.
pub fn input<S: BindingSource>(
    page: &mut ShortcutsPage<S>,
    now: u32,
    kind: u32,
    control: u32,
    flags: u32,
    delta: i32,
    coarse: u32,
) -> u32 {
    let Some(event) = control_event(kind, control, flags, delta, coarse != 0) else {
        return input_result::UNHANDLED;
    };
    let action = page.input(now, &event);
    // compares, not a `match`: a match over the variants compiles to a jump table in the code section, which the ColdFire image check refuses
    if action == PageAction::Unhandled {
        input_result::UNHANDLED
    } else if action == PageAction::Moved {
        input_result::MOVED
    } else if action == PageAction::Changed {
        input_result::CHANGED
    } else if action == PageAction::Close {
        input_result::CLOSE
    } else {
        input_result::CONSUMED
    }
}

/// Defines the `dksp_*` symbols that `dksp_page.h` declares, over pages of the source type `$source`. The one crate that links the page into C invokes it once.
#[macro_export]
macro_rules! export_shortcuts_c_api {
    ($source:ty) => {
        #[no_mangle]
        pub unsafe extern "C" fn dksp_page_count(
            p: *const $crate::shortcuts::ShortcutsPage<$source>,
        ) -> u32 {
            (*p).count() as u32
        }
        #[no_mangle]
        pub unsafe extern "C" fn dksp_page_cursor(
            p: *const $crate::shortcuts::ShortcutsPage<$source>,
        ) -> u32 {
            (*p).cursor() as u32
        }
        /// Fills `out` with row `row`; 0 past the last row.
        #[no_mangle]
        pub unsafe extern "C" fn dksp_page_row(
            p: *const $crate::shortcuts::ShortcutsPage<$source>,
            row: u32,
            out: *mut $crate::shortcuts::capi::CRow,
        ) -> u32 {
            u32::from($crate::shortcuts::capi::row(&*p, row, &mut *out))
        }
        #[no_mangle]
        pub unsafe extern "C" fn dksp_page_prompt(
            p: *const $crate::shortcuts::ShortcutsPage<$source>,
            out: *mut $crate::shortcuts::capi::CPrompt,
        ) {
            $crate::shortcuts::capi::prompt(&*p, &mut *out)
        }
        #[no_mangle]
        pub unsafe extern "C" fn dksp_page_input(
            p: *mut $crate::shortcuts::ShortcutsPage<$source>,
            now: u32,
            kind: u32,
            control: u32,
            flags: u32,
            delta: i32,
            coarse: u32,
        ) -> u32 {
            $crate::shortcuts::capi::input(&mut *p, now, kind, control, flags, delta, coarse)
        }
        /// The answer to the confirm of a stock combination (1 YES, 0 NO); 1 when the page changed.
        #[no_mangle]
        pub unsafe extern "C" fn dksp_page_answer(
            p: *mut $crate::shortcuts::ShortcutsPage<$source>,
            yes: u32,
        ) -> u32 {
            u32::from((*p).answer(yes != 0))
        }
        /// Takes the chord the source captured, if any; 1 when the page changed.
        #[no_mangle]
        pub unsafe extern "C" fn dksp_page_poll(
            p: *mut $crate::shortcuts::ShortcutsPage<$source>,
        ) -> u32 {
            u32::from((*p).poll())
        }
    };
}
