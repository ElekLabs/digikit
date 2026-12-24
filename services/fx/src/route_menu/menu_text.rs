//! The texts of the FX ROUTING popups: a line of upper case ASCII cut to what the popup shows, the names of effects and the toast texts.
use crate::route::Route;
use dkrt_abi::dsp::MAX_FX;

/// Rows the list can have: one for each effect row of the image.
pub const LIST_MAX: usize = MAX_FX;
/// Characters of an effect's name in the list: a row, with the route (`: MASTER`), has to fit the popup, which grows with its widest item up to the screen (about 27 characters; checked on the
/// DN2 with `dyn-fx-gain-sendonly`). A longer name keeps its start and end around `..`.
pub const LIST_NAME_MAX: usize = 19;
/// Characters of the popup title (`DK_UI_ROW` - 1), and of the name in it: the title ends in `ROUTE_TITLE`.
pub(crate) const TITLE_MAX: usize = 23;
pub(crate) const ROUTE_TITLE: &[u8] = b" ROUTE";
/// Characters of a toast (`DK_UI_TOAST` - 1), and of the name in it: the toast of the longest tail (`RESTART TO APPLY`) follows `: `.
pub(crate) const TOAST_MAX: usize = 31;
pub(crate) const TOAST_NAME: usize = TOAST_MAX - 2 - b"RESTART TO APPLY".len();
/// Bytes of a line, the NUL included: a list item is the name (at most `LIST_NAME_MAX`), the column mark and the route. The popup cuts
/// every item to `DK_UI_LIST_TEXT` (80) and the title and toast shorter (above).
pub const LINE_MAX: usize = 48;
/// Between the name of a list item and its route: core/ui starts the route at the same pixel column in every item (`dk_ui_choice`).
pub(crate) const COLUMN: &[u8] = b"\t";
/// The mark of a name cut in the middle.
pub(crate) const ELLIPSIS: &[u8] = b"..";

/// The toast when a dialog is already open, and when the list a popup came from is stale (the user opens the list again).
pub(crate) const BUSY: &str = "BUSY: TRY AGAIN";

/// What follows the route in the toast of a reload that waits for the transport to stop, and of one that is queued or running.
pub(crate) const ON_STOP: &[u8] = b" ON STOP";
pub(crate) const PENDING: &[u8] = b" PENDING";

/// The route texts, indexed by `Route::wire` (0 master, 1 send): the one copy of each.
pub(crate) const ROUTE_TEXT: [&[u8]; 2] = [b"MASTER", b"SEND"];

/// A line of text on the stack: upper case ASCII, NUL terminated, cut to its size.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Line {
    buf: [u8; LINE_MAX],
    len: usize,
}

impl Line {
    pub fn new() -> Line {
        Line {
            buf: [0; LINE_MAX],
            len: 0,
        }
    }

    /// A line of `text`.
    pub fn of(text: &str) -> Line {
        let mut line = Line::new();
        line.put(text.as_bytes());
        line
    }

    /// Add `text`; a byte that is not ASCII shows as `?`, so the line always is valid text.
    pub fn put(&mut self, text: &[u8]) -> &mut Line {
        for b in text {
            if self.len < LINE_MAX - 1 {
                self.buf[self.len] = if b.is_ascii() {
                    b.to_ascii_uppercase()
                } else {
                    b'?'
                };
                self.len += 1;
            }
        }
        self
    }

    /// Add `name`, at most `room` characters: a longer name keeps its start and its end around `..`, so names that differ at the end stay apart.
    pub fn put_fit(&mut self, name: &[u8], room: usize) -> &mut Line {
        if name.len() <= room {
            return self.put(name);
        }
        let keep = room.saturating_sub(ELLIPSIS.len());
        let head = keep - keep / 2;
        self.put(&name[..head])
            .put(ELLIPSIS)
            .put(&name[name.len() - keep / 2..])
    }

    /// The bytes with their terminator, for the C side.
    pub fn as_ptr(&self) -> *const u8 {
        self.buf.as_ptr()
    }

    pub fn as_str(&self) -> &str {
        // SAFETY: `put` stores ASCII only
        unsafe { core::str::from_utf8_unchecked(&self.buf[..self.len]) }
    }
}

impl Default for Line {
    fn default() -> Line {
        Line::new()
    }
}

/// The name of a module id: the part after the last `/`.
pub(crate) fn name_of(id: &[u8]) -> &[u8] {
    id.rsplit(|c| *c == b'/').next().unwrap_or(id)
}

/// The start of a toast about the effect `id`: its name cut to `TOAST_NAME`, then `: `.
pub(crate) fn toast_start(id: &[u8]) -> Line {
    let mut line = Line::new();
    line.put_fit(name_of(id), TOAST_NAME).put(b": ");
    line
}

/// The toast when the values of an effect could not be kept in the project: `FX DATA NOT KEPT: NAME`.
pub(crate) fn not_kept_line(name: &[u8]) -> Line {
    let mut line = Line::new();
    let end = name.iter().position(|c| *c == 0).unwrap_or(name.len());
    line.put(b"FX DATA NOT KEPT: ").put(&name[..end]);
    line
}

/// The toast when the part of the project that holds the module values cannot be read.
pub(crate) fn part_ignored_line() -> Line {
    Line::of("PROJECT DATA IGNORED")
}

/// The toast when a save could not take the values: stock had loaded another project's kits already.
pub(crate) fn not_saved_line() -> Line {
    Line::of("FX DATA NOT SAVED")
}

pub(crate) fn route_text(route: Route) -> &'static [u8] {
    ROUTE_TEXT[route.wire() as usize]
}
