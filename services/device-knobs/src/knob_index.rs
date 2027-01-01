//! [`KnobIndex`]: the codes of the device's sound knobs, in the order of their names, so that a knob leads to its stock row without a walk of the table.
use crate::knob::Knob;
use dkrt_svc_device_knob_rows::{is_knob, StockRow};

/// The most knobs a device has (the Syntakt's machines: about 420).
pub const KNOBS_MAX: usize = 512;

/// The words of a stock row that hold the range.
const MIN_WORD: usize = 2;
const MAX_WORD: usize = 3;

/// The stock rows by code.
pub trait Rows {
    /// The row of `code`; `None` past the last stock row.
    fn row(&self, code: u32) -> Option<&StockRow>;
}

/// One code for each knob, sorted by the knob. The names are held beside the codes: a search reads no row.
pub struct KnobIndex {
    names: [Knob; KNOBS_MAX],
    codes: [u16; KNOBS_MAX],
    n: usize,
}

impl KnobIndex {
    pub const fn new() -> KnobIndex {
        KnobIndex {
            names: [Knob::new(0, 0); KNOBS_MAX],
            codes: [0; KNOBS_MAX],
            n: 0,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.n == 0
    }

    /// Read the rows from code 1 on and keep those that `sound` owners hold. Of two rows of one knob the wider range stays: a narrower one would clamp a value
    /// that the sound holds.
    pub fn build(&mut self, rows: &impl Rows, sound: impl Fn(u32) -> bool) {
        self.n = 0;
        let mut code = 1;
        while let Some(row) = rows.row(code) {
            if is_knob(row) && sound(row[0]) {
                if let Some(knob) = knob_of(row) {
                    self.admit(rows, knob, code as u16, row);
                }
            }
            code += 1;
        }
    }

    fn admit(&mut self, rows: &impl Rows, knob: Knob, code: u16, row: &StockRow) {
        match self.seek(knob) {
            Ok(at) => {
                let held = rows.row(u32::from(self.codes[at]));
                if held.is_some_and(|h| span(row) > span(h)) {
                    self.codes[at] = code;
                }
            }
            Err(at) if self.n < KNOBS_MAX => {
                let mut k = self.n;
                while k > at {
                    self.names[k] = self.names[k - 1];
                    self.codes[k] = self.codes[k - 1];
                    k -= 1;
                }
                self.names[at] = knob;
                self.codes[at] = code;
                self.n += 1;
            }
            Err(_) => {}
        }
    }

    /// Where `knob` is (`Ok`), or where it would be (`Err`).
    fn seek(&self, knob: Knob) -> Result<usize, usize> {
        let (mut lo, mut hi) = (0, self.n);
        while lo < hi {
            let mid = (lo + hi) / 2;
            let there = self.names[mid];
            if there < knob {
                lo = mid + 1;
            } else if there == knob {
                return Ok(mid);
            } else {
                hi = mid;
            }
        }
        Err(lo)
    }

    /// The code of `knob`, `None` for a knob the device does not have.
    pub fn code(&self, knob: Knob) -> Option<u32> {
        let at = self.seek(knob).ok()?;
        Some(u32::from(self.codes[at]))
    }

    /// The first knob after `after` (`None`: the first of all).
    pub fn next(&self, after: Option<Knob>) -> Option<Knob> {
        let at = match after {
            None => 0,
            Some(after) => match self.seek(after) {
                Ok(at) => at + 1,
                Err(at) => at,
            },
        };
        (at < self.n).then(|| self.names[at])
    }
}

impl Default for KnobIndex {
    fn default() -> Self {
        Self::new()
    }
}

/// The name of the knob of a row; `None` for a row without a place in the sound's values.
fn knob_of(row: &StockRow) -> Option<Knob> {
    let owner = u8::try_from(row[0]).ok()?;
    let place = u8::try_from(row[1]).ok()?;
    Some(Knob::new(owner, place))
}

fn span(row: &StockRow) -> i64 {
    i64::from(row[MAX_WORD] as i32) - i64::from(row[MIN_WORD] as i32)
}

#[cfg(test)]
pub(crate) mod fake;
#[cfg(test)]
mod tests;
