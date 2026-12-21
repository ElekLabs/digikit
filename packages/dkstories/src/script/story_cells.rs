//! The cells of a parameter page of a script: what the module shows, read by the page on every event. The script owns the values; a change the page proposes is written back, as a module does.
use super::c_types::CCell;
use dkcontrols::{Cell, CellKind, Cells, TurnCurve};

/// `DK_FEEL_DETENT`, `DK_FEEL_CHOICE` and `DK_FEEL_SWITCH` of <dk/ui/controls/focus.h>.
const FEEL_DETENT: u32 = 0x100;
const FEEL_CHOICE: u32 = 0x101;
const FEEL_SWITCH: u32 = 0x102;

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
                curve: curve_of(c.feel),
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

/// The feel of a cell: the three digikit feels. A stock role needs the device's feel tables, which a story does not carry: a script that names one is wrong, loudly.
fn curve_of(feel: u32) -> TurnCurve {
    if feel == FEEL_DETENT {
        TurnCurve::detent()
    } else if feel == FEEL_CHOICE {
        TurnCurve::choice(3)
    } else if feel == FEEL_SWITCH {
        TurnCurve::switch()
    } else {
        panic!("a story cell has the feel {feel:#x}: only DK_FEEL_DETENT, DK_FEEL_CHOICE and DK_FEEL_SWITCH")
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
