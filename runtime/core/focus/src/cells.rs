use crate::Host;
use dkcontrols::{Cell, CellKind, Cells, TurnCurve};

/// `dk_cell` of focus.h: one cell as the module shows it now.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct CCell {
    pub(crate) is_choice: u32,
    pub(crate) min: i32,
    pub(crate) max: i32,
    pub(crate) value: i32,
    pub(crate) feel: u32,
}

/// `dk_cells` of focus.h: the cells of a page, read through the module's callbacks on every event.
#[repr(C)]
pub struct CCells {
    pub(crate) arg: *mut u8,
    pub(crate) count: Option<unsafe extern "C" fn(arg: *mut u8) -> u32>,
    pub(crate) cell: Option<unsafe extern "C" fn(arg: *mut u8, index: u32, out: *mut CCell)>,
}

/// `DK_FEEL_DETENT`, `DK_FEEL_CHOICE` and `DK_FEEL_SWITCH` of focus.h: the three digikit feels beside the stock roles (`DK_ROW_*`, below 0x100).
const FEEL_DETENT: u32 = 0x100;
const FEEL_CHOICE: u32 = 0x101;
const FEEL_SWITCH: u32 = 0x102;
/// A choice has 2 to 16 labels.
const LABELS: core::ops::RangeInclusive<i32> = 2..=16;

/// Why a cell could not be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BadCell {
    Callbacks,
    Kind(usize),
    Labels(usize),
    Feel(usize),
}

impl BadCell {
    /// The refusal text and its detail.
    pub(crate) fn refusal(self) -> (&'static str, u32) {
        // if-let chains, not a `match`: see `CRoute::cells`
        if let BadCell::Kind(i) = self {
            ("dk_cell is_choice", i as u32)
        } else if let BadCell::Labels(i) = self {
            ("dk_cell labels", i as u32)
        } else if let BadCell::Feel(i) = self {
            ("dk_cell feel", i as u32)
        } else {
            ("dk_cell callback", 0)
        }
    }
}

/// The turn curve of a feel: the stock role `feel` on `device` (the one feel table the machine rows use), or a digikit feel; `None` for a value that is neither.
fn curve(device: u32, feel: u32) -> Option<TurnCurve> {
    match feel {
        FEEL_DETENT => Some(TurnCurve::detent()),
        FEEL_CHOICE => Some(TurnCurve::choice(3)),
        FEEL_SWITCH => Some(TurnCurve::switch()),
        role => dkcontrols::feel::curve(device, role),
    }
}

/// The cells of one call: the module's callbacks read through the [`Cells`] view, after [`check`](CCellsView::check) found every cell readable.
pub(crate) struct CCellsView<'a> {
    cells: &'a CCells,
    device: u32,
}

impl<'a> CCellsView<'a> {
    pub(crate) fn new<H: Host>(host: &H, cells: &'a CCells) -> CCellsView<'a> {
        CCellsView {
            cells,
            device: host.device(),
        }
    }

    fn read(&self, index: usize) -> Result<Cell, BadCell> {
        let Some(fill) = self.cells.cell else {
            return Err(BadCell::Callbacks);
        };
        let mut raw = CCell::default();
        // SAFETY: the module's callback, with the arg it gave and a valid out
        unsafe { fill(self.cells.arg, index as u32, &mut raw) };
        let kind = match raw.is_choice {
            0 => CellKind::Number {
                min: raw.min,
                max: raw.max,
            },
            1 if raw.min == 0 && LABELS.contains(&raw.max.saturating_add(1)) => CellKind::Choice {
                labels: (raw.max + 1) as u8,
            },
            1 => return Err(BadCell::Labels(index)),
            _ => return Err(BadCell::Kind(index)),
        };
        let curve = curve(self.device, raw.feel).ok_or(BadCell::Feel(index))?;
        Ok(Cell {
            kind,
            value: raw.value,
            curve,
        })
    }

    /// Every cell there is now can be read: the first that cannot, or `Ok`. Its range against its feel is the behaviour's check (`Cell::fits`).
    pub(crate) fn check(&self) -> Result<(), BadCell> {
        if self.cells.count.is_none() {
            return Err(BadCell::Callbacks);
        }
        (0..self.count()).try_for_each(|i| self.read(i).map(drop))
    }
}

impl Cells for CCellsView<'_> {
    fn count(&self) -> usize {
        match self.cells.count {
            // SAFETY: the module's callback, with the arg it gave
            Some(count) => unsafe { count(self.cells.arg) as usize },
            None => 0,
        }
    }

    /// A cell [`check`](CCellsView::check) passed. A module that changes its cells between the check and the read gets an empty one-value cell, which no turn changes.
    fn cell(&self, index: usize) -> Cell {
        self.read(index).unwrap_or(Cell {
            kind: CellKind::Number { min: 0, max: 0 },
            value: 0,
            curve: TurnCurve::detent(),
        })
    }
}
