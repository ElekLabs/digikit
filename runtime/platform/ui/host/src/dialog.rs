use crate::*;
use std::ffi::{c_char, c_int, c_void};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DialogKind {
    Confirm,
    Choice,
    /// The stock Message window: two lines, closed by a key, no answer.
    Message,
}

pub(crate) struct Dialog {
    pub kind: DialogKind,
    pub title: String,
    pub text: String,
    pub items: Vec<String>,
    /// The item the popup opens on (a choice only).
    pub selected: usize,
    pub confirm_done: Option<extern "C" fn(Ctx, c_int)>,
    pub ctx: Ctx,
}

#[no_mangle]
pub extern "C" fn dk_ui_confirm(
    _ui: *mut c_void,
    title: *const c_char,
    text: *const c_char,
    done: Option<extern "C" fn(Ctx, c_int)>,
    ctx: Ctx,
) -> c_int {
    with(|s| {
        if !s.has(CAP_CONFIRM) || s.dialog.is_some() {
            return -1;
        }
        let (title, text) = (text_cut(title, 80), text_cut(text, 80));
        s.log(format!("confirm {title}"));
        s.dialog = Some(Dialog {
            kind: DialogKind::Confirm,
            title,
            text,
            items: vec![],
            selected: 0,
            confirm_done: done,
            ctx,
        });
        0
    })
}

/// Two centred lines, closed by the user. 0 when shown or waiting: a message that finds a dialog open waits (one at most, a newer one replaces it) and opens when that dialog has closed.
#[no_mangle]
pub extern "C" fn dk_ui_message(
    _ui: *mut c_void,
    line1: *const c_char,
    line2: *const c_char,
) -> c_int {
    with(|s| {
        if !s.has(CAP_MESSAGE) {
            return -1;
        }
        let (a, b) = (text_cut(line1, MESSAGE_LINE), text_cut(line2, MESSAGE_LINE));
        s.log(format!("message {a}"));
        if s.dialog.is_some() {
            s.waiting_message = Some((a, b));
        } else {
            s.dialog = Some(message(a, b));
        }
        0
    })
}

/// The longest line the fake keeps (the real service cuts a line to the pixels that fit the box, about 18 characters, and holds at most 32).
const MESSAGE_LINE: usize = 32;

fn message(title: String, text: String) -> Dialog {
    Dialog {
        kind: DialogKind::Message,
        title,
        text,
        items: vec![],
        selected: 0,
        confirm_done: None,
        ctx: std::ptr::null_mut(),
    }
}

/// A dialog has closed: the message that waited for it opens.
pub(crate) fn open_waiting_message() {
    with(|s| {
        if s.dialog.is_none() {
            if let Some((a, b)) = s.waiting_message.take() {
                s.dialog = Some(message(a, b));
            }
        }
    });
}

/// An item keeps a tab as it is: the real service turns "NAME\tREST" into pixel padding (`choice_item` of dialog_windows.c, `<dk/platform/ui_text.h>`), which the fake does not model.
///
/// # Safety
/// `items` points at `n` valid C strings.
#[no_mangle]
pub unsafe extern "C" fn dk_ui_choice(
    ui: *mut c_void,
    title: *const c_char,
    items: *const *const c_char,
    n: c_int,
    done: Option<extern "C" fn(Ctx, c_int)>,
    ctx: Ctx,
) -> c_int {
    unsafe { dk_ui_choice_at(ui, title, items, n, 0, done, ctx) }
}

/// The popup opens on item `start`; one outside 0..n-1 opens on item 0, as the real service does.
///
/// # Safety
/// `items` points at `n` valid C strings.
#[no_mangle]
pub unsafe extern "C" fn dk_ui_choice_at(
    _ui: *mut c_void,
    title: *const c_char,
    items: *const *const c_char,
    n: c_int,
    start: c_int,
    done: Option<extern "C" fn(Ctx, c_int)>,
    ctx: Ctx,
) -> c_int {
    with(|s| {
        if !s.has(CAP_CHOICE) || s.dialog.is_some() || n <= 0 || items.is_null() {
            return -1;
        }
        let items = (0..n as usize)
            .map(|i| text_cut(unsafe { *items.add(i) }, DK_UI_LIST_TEXT - 1))
            .collect();
        let title = row_text(title);
        s.log(format!("choice {title}"));
        s.dialog = Some(Dialog {
            kind: DialogKind::Choice,
            title,
            text: String::new(),
            items,
            selected: if (0..n).contains(&start) {
                start as usize
            } else {
                0
            },
            confirm_done: done,
            ctx,
        });
        0
    })
}
