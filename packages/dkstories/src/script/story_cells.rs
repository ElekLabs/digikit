//! The cells of a parameter page of a script: what the module shows, read by the page on every event. The script owns the values; a change the page proposes is written back, as a module does.
use super::c_types::CCell;
use dkcontrols::{curve_of_feel, Cell, CellKind, Cells};

pub struct StoryCells {
    cells: Vec<Cell>,
}

impl StoryCells {
    pub fn new(declared: &[CCell]) -> StoryCells {
        let cells = declared
            .iter()
            .map(|c| Cell {
                kind: if c.is_choice != 0 {
                    CellKind::Choice {
                        labels: (c.max + 1) as u8,
                    }
                } else {
                    CellKind::Number {
                        min: c.min,
                        max: c.max,
                    }
                },
                value: c.value,
                curve: curve_of_feel(c.feel).unwrap_or_else(|| {
                    // a stock role needs the device files' feel tables, which a story does not carry: a script that names one is wrong, loudly
                    panic!(
                        "a story cell has the feel {:#x}: only the digikit feels",
                        c.feel
                    )
                }),
            })
            .collect();
        StoryCells { cells }
    }

    /// The module writes the value the page proposed.
    pub fn set(&mut self, index: usize, value: i32) {
        self.cells[index].value = value;
    }

    pub fn value(&self, index: usize) -> i32 {
        self.cells[index].value
    }
}

impl Cells for StoryCells {
    fn count(&self) -> usize {
        self.cells.len()
    }

    fn cell(&self, index: usize) -> Cell {
        self.cells[index]
    }
}
