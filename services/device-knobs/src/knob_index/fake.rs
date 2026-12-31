use super::*;

/// A table of rows: code 0 is no row, as on a device.
#[derive(Default)]
pub struct FakeRows(pub Vec<StockRow>);

impl FakeRows {
    pub fn new() -> FakeRows {
        FakeRows(vec![[0; 13]])
    }

    /// Append the row of a knob of `owner` at `place` with the range `min ..= max`; its code.
    pub fn add(&mut self, owner: u32, place: u32, min: u32, max: u32) -> u32 {
        let mut row: StockRow = [0; 13];
        (row[0], row[1], row[MIN_WORD], row[MAX_WORD]) = (owner, place, min, max);
        self.0.push(row);
        self.0.len() as u32 - 1
    }
}

impl Rows for FakeRows {
    fn row(&self, code: u32) -> Option<&StockRow> {
        self.0.get(code as usize).filter(|_| code != 0)
    }
}
