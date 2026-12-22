//! The C boundary of the SHORTCUTS page (`runtime/apps/digikit-menu/src/dksp_page.h` declares it): plain functions over a [`ShortcutsPage`] that C holds as an opaque pointer, and [`export_c_api!`], which
//! defines the `dksp_*` symbols for the one source type of the one place that links the page (the stories now, the system package later).

use super::{BindingSource, Level, Mark, Note, PageAction, RowView, ShortcutsPage};
use dkcontrols::control_event;

/// The text of a row as C draws it: fixed arrays of NUL-ended upper case text, cut to fit (`dksp_row` of the header).
#[repr(C)]
pub struct CRow {
    /// 0 a module, 1 an action.
    pub kind: u8,
    /// The marks as bits of [`mark_bit`].
    pub marks: u8,
    /// The one character shown before the keys (the first mark's symbol); 0 for none.
    pub mark: u8,
    /// A module's name or an action's label.
    pub name: [u8; 40],
    /// An action's keys; a module's number of actions.
    pub keys: [u8; 24],
}

/// A line of text: the title or the bottom line (`dksp_line` of the header).
#[repr(C)]
pub struct CLine {
    pub text: [u8; 64],
}

/// The level for C: 0 the modules, 1 the actions of one.
pub fn level<S: BindingSource>(page: &ShortcutsPage<S>) -> u32 {
    u32::from(page.level() == Level::Actions)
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

/// `parts` in upper case one after the other in `out`, NUL-ended and cut to fit.
fn put_parts(out: &mut [u8], parts: &[&str]) {
    out.fill(0);
    let room = out.len() - 1;
    let mut at = 0;
    for b in parts.iter().flat_map(|p| p.bytes()) {
        if at < room {
            out[at] = b.to_ascii_uppercase();
            at += 1;
        }
    }
}

/// The decimal text of `n`, for a count of actions.
fn put_number(out: &mut [u8], n: usize) {
    let mut digits = [0u8; 20];
    let mut len = 0;
    let mut rest = n;
    loop {
        digits[len] = b'0' + (rest % 10) as u8;
        len += 1;
        rest /= 10;
        if rest == 0 {
            break;
        }
    }
    out.fill(0);
    let room = out.len() - 1;
    for (slot, d) in out[..room].iter_mut().zip(digits[..len].iter().rev()) {
        *slot = *d;
    }
}

/// Row `row` of the level for C; false past the last row.
pub fn row<S: BindingSource>(page: &ShortcutsPage<S>, row: u32, out: &mut CRow) -> bool {
    let Some(view) = page.row(row as usize) else {
        return false;
    };
    out.name.fill(0);
    out.keys.fill(0);
    out.mark = 0;
    out.marks = 0;
    match view {
        RowView::Module {
            name,
            actions,
            clash,
        } => {
            out.kind = 0;
            put(&mut out.name, name);
            put_number(&mut out.keys, actions);
            if clash {
                out.marks = mark_bit(Mark::Clash);
                out.mark = Mark::Clash.symbol() as u8;
            }
        }
        RowView::Action { row, keys, marks } => {
            out.kind = 1;
            put(&mut out.name, row.label);
            put(&mut out.keys, keys.as_str());
            if let Some(first) = marks.first() {
                out.mark = first.symbol() as u8;
            }
            out.marks = marks.iter().fold(0, |bits, m| bits | mark_bit(m));
        }
    }
    true
}

/// The title for C: SHORTCUTS, and on the second level the open module after it.
pub fn title<S: BindingSource>(page: &ShortcutsPage<S>, out: &mut CLine) {
    match page.open_module_name() {
        Some(module) => put_parts(&mut out.text, &["SHORTCUTS > ", module]),
        None => put_parts(&mut out.text, &["SHORTCUTS"]),
    }
}

/// The bottom line for C: what the page says about the selected row, or what it waits for; empty for nothing.
pub fn note<S: BindingSource>(page: &ShortcutsPage<S>, out: &mut CLine) {
    match page.note() {
        Note::None => put_parts(&mut out.text, &[]),
        Note::ClashWith { module, more: 0 } => put_parts(&mut out.text, &["CLASH WITH ", module]),
        Note::ClashWith { module, more } => {
            let mut digits = [0u8; 24];
            put_number(&mut digits, more);
            let n = core::str::from_utf8(&digits)
                .unwrap_or("")
                .trim_end_matches('\0');
            put_parts(&mut out.text, &["CLASH WITH ", module, " +", n])
        }
        Note::Stock(what) => put_parts(&mut out.text, &["STOCK: ", what]),
        Note::PageOnly => put_parts(&mut out.text, &["ONLY ON ONE PAGE"]),
        Note::Changed => put_parts(&mut out.text, &["CHANGED, FUNC+NO RESETS"]),
        Note::Capturing { .. } => put_parts(&mut out.text, &["PRESS THE NEW KEYS  NO CANCELS"]),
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
        /// The title and the bottom line.
        #[no_mangle]
        pub unsafe extern "C" fn dksp_page_title(
            p: *const $crate::shortcuts::ShortcutsPage<$source>,
            out: *mut $crate::shortcuts::capi::CLine,
        ) {
            $crate::shortcuts::capi::title(&*p, &mut *out)
        }
        #[no_mangle]
        pub unsafe extern "C" fn dksp_page_note(
            p: *const $crate::shortcuts::ShortcutsPage<$source>,
            out: *mut $crate::shortcuts::capi::CLine,
        ) {
            $crate::shortcuts::capi::note(&*p, &mut *out)
        }
        /// 0 the list of modules, 1 the actions of one module.
        #[no_mangle]
        pub unsafe extern "C" fn dksp_page_level(
            p: *const $crate::shortcuts::ShortcutsPage<$source>,
        ) -> u32 {
            $crate::shortcuts::capi::level(&*p)
        }
        /// The first row of the window the list shows.
        #[no_mangle]
        pub unsafe extern "C" fn dksp_page_top(
            p: *const $crate::shortcuts::ShortcutsPage<$source>,
        ) -> u32 {
            (*p).top() as u32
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
