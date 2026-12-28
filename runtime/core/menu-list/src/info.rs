//! The INFO page of a module as label and value rows: which rows there are, their order and their words. The facts come from the menu (the catalogue and the fit rule); the rows are decided here, so a host test
//! runs them over plain facts.

use crate::{ModuleEntry, RowText, TextOut};

/// The bytes of a row's value (the longest is `NO: `, the fit rule's reason of 40 bytes and who holds the resource).
pub const VALUE_MAX: usize = 80;
/// The longest label of a row, in bytes (`VERSION`).
pub const LABEL_MAX: usize = 8;
/// The most rows a page has: kind, version, author, size, DSP, CPU, needs, fit, status, the boot's result and the trace build.
pub const MAX_ROWS: usize = 11;

/// Whether the module fits next to the checked ones, as the fit rule (`dkrt_fit`) says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fit<'a> {
    Fits,
    /// It does not fit; the text is the first pool that is short (`DSP 400K > 254K FREE`).
    Wont(&'a str),
    /// This runtime or device does not load the module; the text says why (`BUILT FOR 0.19.0`), or is empty.
    NotCompatible(&'a str),
    /// The rule says it fits, but it did not count every module that will load.
    Unknown,
}

impl<'a> Fit<'a> {
    /// The answer for `code` (0 the rule says fits, 1 it does not, 2 not compatible; 1 and 2 with their `reason`). `unknown`: the selection says that the rule did not count every module
    /// ([`Selection::fit_unknown`](crate::Selection::fit_unknown)); that takes back a "fits" only.
    pub fn of(code: u8, reason: &'a str, unknown: bool) -> Fit<'a> {
        if code == 1 {
            Fit::Wont(reason)
        } else if code == 2 {
            Fit::NotCompatible(reason)
        } else if unknown {
            Fit::Unknown
        } else {
            Fit::Fits
        }
    }
}

/// What the menu knows of one module beyond its [`ModuleEntry`]. An empty text is a fact the menu does not have: the row says `--`.
#[derive(Clone, Copy, Debug)]
pub struct InfoFacts<'a> {
    pub author: &'a str,
    /// `major << 16 | minor << 8 | patch`, or none when the header has no version.
    pub version: Option<u32>,
    /// The memory the module takes, as text (`259K`).
    pub size: &'a str,
    /// The module's share of the DSP when it runs alone (`DSP 12%`).
    pub dsp: &'a str,
    pub cpu: &'a str,
    /// The services and pools the module needs, as text; empty for none, and then there is no row.
    pub needs: &'a str,
    pub fit: Fit<'a>,
    /// What the boot said of the module (`OK`, `REFUSED FULL CPU`), empty when it was not in the boot or the needs row says it.
    pub result: &'a str,
    /// The file is a build with `--trace`.
    pub traced: bool,
}

/// One row: its label is a word of the page, its value is text of up to [`VALUE_MAX`] bytes.
#[derive(Clone, Copy, Debug)]
pub struct InfoRow {
    pub label: &'static str,
    value: RowText<{ VALUE_MAX + 1 }>,
}

impl InfoRow {
    pub const BLANK: InfoRow = InfoRow {
        label: "",
        value: RowText::EMPTY,
    };

    /// The value text.
    pub fn value(&self) -> &str {
        self.value.as_str()
    }
}

/// The rows as they are made: there is room for [`MAX_ROWS`], which is every row a page can have.
struct Page<'r> {
    out: &'r mut [InfoRow; MAX_ROWS],
    count: usize,
}

impl Page<'_> {
    /// The next row, `--` for an empty `value`; returns the writer of its value.
    fn row(&mut self, label: &'static str, value: &str) -> TextOut<'_> {
        let row = &mut self.out[self.count];
        self.count += 1;
        *row = InfoRow::BLANK;
        row.label = label;
        row.value
            .out()
            .put(if value.is_empty() { "--" } else { value });
        row.value.out()
    }
}

/// The page of `entry` and its `facts` into `out`; returns the rows written.
pub fn rows(entry: &ModuleEntry, facts: &InfoFacts, out: &mut [InfoRow; MAX_ROWS]) -> usize {
    let mut page = Page { out, count: 0 };
    let mut version = RowText::<16>::EMPTY;
    if let Some(v) = facts.version {
        version
            .out()
            .number(v >> 16)
            .put(".")
            .number(v >> 8 & 255)
            .put(".")
            .number(v & 255);
    }
    // an unknown fact reads `--`, not a blank that looks like an empty value
    page.row("KIND", entry.category.word());
    page.row("VERSION", version.as_str());
    page.row("AUTHOR", facts.author);
    page.row("SIZE", facts.size);
    page.row("DSP", facts.dsp);
    page.row("CPU", facts.cpu);
    if !facts.needs.is_empty() {
        page.row("NEEDS", facts.needs);
    }
    // compares, not a `match`: a match over the variants may compile to a jump table, which the ColdFire image check refuses
    if let Fit::Wont(reason) = facts.fit {
        page.row("FITS", "NO: ").put(reason);
    } else if let Fit::NotCompatible(why) = facts.fit {
        if why.is_empty() {
            page.row("FITS", "NOT COMPATIBLE");
        } else {
            page.row("FITS", "NO: ").put(why);
        }
    } else if facts.fit == Fit::Unknown {
        page.row("FITS", "UNKNOWN");
    } else {
        page.row("FITS", "YES");
    }
    page.row("STATUS", entry.status().map_or("NOT LOADED", |s| s.word()));
    if !facts.result.is_empty() {
        page.row("RESULT", facts.result);
    }
    if facts.traced {
        page.row("TRACE", "YES");
    }
    page.count
}

#[cfg(test)]
mod tests;
