//! The ABOUT page: what is wrong first (safe mode, a card the runtime does not write, a stopped DSP, the last fault, a selection that cannot be read, a boot module whose file is gone), then the
//! versions, the boot and the memory as label and value rows. The facts come from the menu; which rows there are, their order and their words are decided here.

use crate::RowText;
use dkrt_sdk::{DkrtDiag, CARD_FOREIGN, CARD_UNREADABLE, FAULT_ROWS};

#[cfg(test)]
mod tests;

/// The bytes of a problem's text (the longest is a module's name and its result).
pub const PROBLEM_BYTES: usize = 48;
/// The most problems the page holds.
pub const PROBLEMS: usize = 24;
/// The label and value rows, and the bytes of their cells.
pub const ROWS: usize = 6;
pub const LABEL_BYTES: usize = 12;
pub const VALUE_BYTES: usize = 20;

/// A boot module with no file on the card (`dkm_unlisted`): its name and what the boot said of it.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Unlisted {
    pub name: RowText<24>,
    pub result: RowText<28>,
}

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
    pub unlisted: &'a [Unlisted],
}

/// The page's rows (`dkm_about_page`).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct AboutPage {
    problem_count: u32,
    problem: [RowText<PROBLEM_BYTES>; PROBLEMS],
    label: [RowText<LABEL_BYTES>; ROWS],
    value: [RowText<VALUE_BYTES>; ROWS],
}

impl AboutPage {
    pub const EMPTY: AboutPage = AboutPage {
        problem_count: 0,
        problem: [RowText::EMPTY; PROBLEMS],
        label: [RowText::EMPTY; ROWS],
        value: [RowText::EMPTY; ROWS],
    };

    /// The problems, the first at the top.
    pub fn problem_count(&self) -> usize {
        (self.problem_count as usize).min(PROBLEMS)
    }

    pub fn problem(&self, i: usize) -> &str {
        self.problem.get(i).map_or("", RowText::as_str)
    }

    /// Row `i` of the label and value rows.
    pub fn row(&self, i: usize) -> (&str, &str) {
        (
            self.label.get(i).map_or("", RowText::as_str),
            self.value.get(i).map_or("", RowText::as_str),
        )
    }

    fn add(&mut self, text: impl FnOnce(&mut RowText<PROBLEM_BYTES>)) {
        let at = self.problem_count as usize;
        if at < PROBLEMS {
            self.problem[at] = RowText::EMPTY;
            text(&mut self.problem[at]);
            self.problem_count += 1;
        }
    }

    fn set(&mut self, i: usize, label: &str, value: impl FnOnce(&mut RowText<VALUE_BYTES>)) {
        self.label[i] = RowText::EMPTY;
        self.value[i] = RowText::EMPTY;
        self.label[i].put(label);
        value(&mut self.value[i]);
    }

    /// Row `i` of the page as one line of text, problems first: what the menu keeps for the device tests (`RUNTIME 0.2.0`, `BOOT: 3 OF 3 OK`, `RAM KEPT: YES`). Empty past the last.
    pub fn line(&self, i: usize, out: &mut RowText<PROBLEM_BYTES>) -> bool {
        *out = RowText::EMPTY;
        let problems = self.problem_count();
        if i < problems {
            out.put(self.problem(i));
            return true;
        }
        let k = i - problems;
        if k >= ROWS {
            return false;
        }
        let (label, value) = self.row(k);
        out.put(label);
        if label == "BOOT" || label == "RAM KEPT" {
            out.put(":");
        }
        out.put(" ").put(value);
        true
    }
}

/// What the DSP's last breadcrumb says: the step, the voice and the machine type (finding 48).
fn crumb(t: &mut RowText<PROBLEM_BYTES>, crumb: u32) {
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

/// The page of `f` into `page`.
pub fn rows(f: &AboutFacts, page: &mut AboutPage) {
    let d = f.diag;
    page.problem_count = 0;
    if !f.safe.is_empty() {
        page.add(|t| {
            t.put("SAFE: ").put(f.safe);
        });
    }
    // a card the runtime does not write: why, and what that switches off
    if d.card_state == CARD_FOREIGN || d.card_state == CARD_UNREADABLE {
        page.add(|t| {
            t.put("CARD READ-ONLY");
        });
        page.add(|t| {
            if d.card_state == CARD_FOREIGN {
                t.put("NOT OURS AT ").number(d.card_first_nonblank);
            } else {
                t.put("CARD UNREADABLE");
            }
        });
        page.add(|t| {
            t.put("NO BOOT COUNTER");
        });
    }
    if d.dsp_stopped != 0 {
        page.add(|t| {
            t.put("DSP STOPPED");
        });
        if d.dsp_crumb != 0 {
            page.add(|t| crumb(t, d.dsp_crumb));
        }
    }
    // the last fault (a CPU crash or a DSP stop), kept on the card, as the runtime words it
    for text in d
        .fault_text
        .iter()
        .take((d.fault_rows as usize).min(FAULT_ROWS))
    {
        page.add(|t| {
            t.push(text);
        });
    }
    if f.selection_error {
        page.add(|t| {
            t.put("SELECTION READ ERROR");
        });
    }
    for u in f.unlisted {
        page.add(|t| {
            t.put(u.name.as_str()).put(" ").put(u.result.as_str());
        });
    }
    page.set(0, "DIGIKIT", |v| {
        v.put(f.version);
    });
    page.set(1, "RUNTIME", |v| {
        v.number(f.runtime >> 16)
            .put(".")
            .number(f.runtime >> 8 & 255)
            .put(".")
            .number(f.runtime & 255);
    });
    page.set(2, "BOOT", |v| {
        v.number(f.boot_loaded)
            .put(" OF ")
            .number(f.boot_count)
            .put(" OK");
    });
    page.set(3, "MODULES", |v| {
        v.number(f.modules_loaded).put(" LOADED");
    });
    page.set(4, "FREE", |v| {
        v.number(f.free / 1024).put(" KB");
    });
    page.set(5, "RAM KEPT", |v| {
        v.put(if d.ram_kept != 0 { "YES" } else { "NO" });
    });
}
