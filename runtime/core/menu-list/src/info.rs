//! The INFO page of a module as label and value rows: which rows there are, their order and their words. The facts come from the menu (the catalogue and the fit rule); the rows are decided here, so a host test
//! runs them over plain facts.

use crate::ModuleEntry;

/// The bytes of a row's value (the longest is `NO: ` and the fit rule's reason, 40 bytes).
pub const VALUE_MAX: usize = 48;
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
    /// The module is not compatible with this device.
    NotCompatible,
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
    value: [u8; VALUE_MAX],
    len: u8,
}

impl InfoRow {
    pub const BLANK: InfoRow = InfoRow {
        label: "",
        value: [0; VALUE_MAX],
        len: 0,
    };

    /// The value text.
    pub fn value(&self) -> &str {
        core::str::from_utf8(&self.value[..self.len as usize]).unwrap_or("")
    }
}

/// A row's value as it is written: pieces joined, cut to [`VALUE_MAX`] bytes (on a character boundary, since the pieces are ASCII or whole strings).
struct Writer<'r>(&'r mut InfoRow);

impl Writer<'_> {
    fn put(&mut self, s: &str) {
        for b in s.bytes() {
            if (self.0.len as usize) < VALUE_MAX {
                self.0.value[self.0.len as usize] = b;
                self.0.len += 1;
            }
        }
    }

    fn number(&mut self, n: u32) {
        let mut digits = [0u8; 10];
        let mut k = digits.len();
        let mut n = n;
        loop {
            k -= 1;
            digits[k] = b'0' + (n % 10) as u8;
            n /= 10;
            if n == 0 {
                break;
            }
        }
        for d in &digits[k..] {
            self.put(core::str::from_utf8(core::slice::from_ref(d)).unwrap_or(""));
        }
    }
}

/// The page of `entry` and its `facts` into `out`; returns the rows written.
pub fn rows(entry: &ModuleEntry, facts: &InfoFacts, out: &mut [InfoRow; MAX_ROWS]) -> usize {
    let mut n = 0;
    let mut row = |label: &'static str, write: &dyn Fn(&mut Writer)| {
        out[n] = InfoRow::BLANK;
        out[n].label = label;
        write(&mut Writer(&mut out[n]));
        n += 1;
    };
    // an unknown fact reads `--`, not a blank that looks like an empty value
    let text = |w: &mut Writer, s: &str| w.put(if s.is_empty() { "--" } else { s });
    row("KIND", &|w| w.put(entry.category.word()));
    row("VERSION", &|w| match facts.version {
        Some(v) => {
            w.number(v >> 16);
            w.put(".");
            w.number(v >> 8 & 255);
            w.put(".");
            w.number(v & 255);
        }
        None => w.put("--"),
    });
    row("AUTHOR", &|w| text(w, facts.author));
    row("SIZE", &|w| text(w, facts.size));
    row("DSP", &|w| text(w, facts.dsp));
    row("CPU", &|w| text(w, facts.cpu));
    if !facts.needs.is_empty() {
        row("NEEDS", &|w| w.put(facts.needs));
    }
    // compares, not a `match`: a match over three variants may compile to a jump table, which the ColdFire image check refuses
    row("FITS", &|w| {
        if let Fit::Wont(reason) = facts.fit {
            w.put("NO: ");
            w.put(reason);
        } else if facts.fit == Fit::NotCompatible {
            w.put("NOT COMPATIBLE");
        } else {
            w.put("YES");
        }
    });
    row("STATUS", &|w| {
        w.put(entry.status().map_or("NOT LOADED", |s| s.word()))
    });
    if !facts.result.is_empty() {
        row("RESULT", &|w| w.put(facts.result));
    }
    if facts.traced {
        row("TRACE", &|w| w.put("YES"));
    }
    n
}

#[cfg(test)]
mod tests;
