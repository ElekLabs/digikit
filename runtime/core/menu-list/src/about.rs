//! The ABOUT page: what is wrong first (safe mode, a card the runtime does not write, a stopped DSP, the last fault, a selection that cannot be read, a boot module whose file is gone), then the
//! versions, the boot and the memory as label and value rows. The facts come from the menu; which rows there are, their order and their words are decided here.

use crate::row::{Picker, Row};
use crate::{RowText, TextOut};
use dkrt_sdk::{DkrtDiag, CARD_FOREIGN, CARD_UNREADABLE, FAULT_ROWS};

#[cfg(test)]
mod tests;

/// The bytes of the name and of the result of a boot module with no file, their NUL included.
pub const NAME_BYTES: usize = 24;
pub const RESULT_BYTES: usize = 28;

/// The boot's `k`th module with no file on the card: its name and what the boot said of it; false past the last.
pub type Unlisted<'a> =
    dyn Fn(usize, &mut RowText<NAME_BYTES>, &mut RowText<RESULT_BYTES>) -> bool + 'a;

/// What the menu knows (`dkm_about` of `dkm_pages.h`).
pub struct AboutFacts<'a> {
    /// digikit's own version, as the menu names it.
    pub version: &'a str,
    /// The runtime's, `major << 16 | minor << 8 | patch`.
    pub runtime: u32,
    pub boot_loaded: u32,
    pub boot_count: u32,
    pub modules_loaded: u32,
    /// Bytes free of the module arena.
    pub free: u32,
    /// Why safe mode is on, empty when it is not.
    pub safe: &'a str,
    pub selection_error: bool,
    pub diag: &'a DkrtDiag,
    /// How many boot modules have no file; `unlisted(k)` words the `k`th, and only the row asked for does.
    pub unlisted_count: usize,
    pub unlisted: &'a Unlisted<'a>,
}

/// What the DSP's last breadcrumb says: the step, the voice and the machine type (finding 48).
fn crumb(t: &mut TextOut, crumb: u32) {
    const STEP: [&str; 8] = [
        "?", "ENTER", "FOUND", "STOCK", "CALL", "RET", "COPY", "DONE",
    ];
    t.put("LAST: ")
        .put(STEP.get((crumb & 0xff) as usize).copied().unwrap_or("?"))
        .put(" V")
        .number((crumb >> 8) & 0xff)
        .put(" T")
        .number(crumb >> 16);
}

/// A problem: a note, with the text `words` gives it.
fn problem(g: &mut Picker, words: impl FnOnce(&mut TextOut)) {
    if let Some(row) = g.row(b"") {
        words(&mut row.label.out());
    }
}

fn note(g: &mut Picker, text: &str) {
    g.row(text.as_bytes());
}

/// Row `i` of the page of `f` into `out`: what is wrong first, then the label and value rows. Returns the rows the page has.
pub fn row(f: &AboutFacts, i: usize, out: &mut Row) -> usize {
    let d = f.diag;
    let mut g = Picker::new(i, out);
    if !f.safe.is_empty() {
        problem(&mut g, |t| {
            t.put("SAFE: ").put(f.safe);
        });
    }
    // a card the runtime does not write: why, and what that switches off
    if d.card_state == CARD_FOREIGN || d.card_state == CARD_UNREADABLE {
        note(&mut g, "CARD READ-ONLY");
        if d.card_state == CARD_FOREIGN {
            problem(&mut g, |t| {
                t.put("NOT OURS AT ").number(d.card_first_nonblank);
            });
        } else {
            note(&mut g, "CARD UNREADABLE");
        }
        note(&mut g, "NO BOOT COUNTER");
    }
    if d.dsp_stopped != 0 {
        note(&mut g, "DSP STOPPED");
        if d.dsp_crumb != 0 {
            problem(&mut g, |t| crumb(t, d.dsp_crumb));
        }
    }
    // the last fault (a CPU crash or a DSP stop), kept on the card, as the runtime words it
    for text in d
        .fault_text
        .iter()
        .take((d.fault_rows as usize).min(FAULT_ROWS))
    {
        g.row(text);
    }
    if f.selection_error {
        note(&mut g, "SELECTION READ ERROR");
    }
    for k in 0..f.unlisted_count {
        problem(&mut g, |t| {
            let (mut name, mut result) = (RowText::EMPTY, RowText::EMPTY);
            if (f.unlisted)(k, &mut name, &mut result) {
                t.put(name.as_str()).put(" ").put(result.as_str());
            }
        });
    }
    if let Some(row) = g.row(b"DIGIKIT") {
        row.value.out().put(f.version);
    }
    if let Some(row) = g.row(b"RUNTIME") {
        row.value
            .out()
            .number(f.runtime >> 16)
            .put(".")
            .number(f.runtime >> 8 & 255)
            .put(".")
            .number(f.runtime & 255);
    }
    if let Some(row) = g.row(b"BOOT") {
        row.value
            .out()
            .number(f.boot_loaded)
            .put(" OF ")
            .number(f.boot_count)
            .put(" OK");
    }
    if let Some(row) = g.row(b"MODULES") {
        row.value.out().number(f.modules_loaded).put(" LOADED");
    }
    if let Some(row) = g.row(b"FREE") {
        row.value.out().number(f.free / 1024).put(" KB");
    }
    g.count()
}
