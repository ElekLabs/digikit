use crate::{Cells, NoCells, Rows};

/// What the owner's own memory gives [`Focus::route`](crate::Focus::route) for the kind of component that has the focus: the cells of a parameter page, the rows of a list. Built for one
/// call and never kept (immediate mode: the focus holds no reference to the owner's data). A new kind of source is a new method here, not a new argument of `route`.
#[derive(Clone, Copy)]
pub struct Sources<'a> {
    cells: &'a dyn Cells,
    rows: Option<&'a dyn Rows>,
}

impl<'a> Sources<'a> {
    /// No sources: for a focus whose components read none.
    pub fn none() -> Sources<'a> {
        Sources {
            cells: &NoCells,
            rows: None,
        }
    }

    /// These cells for a parameter page.
    pub fn with_cells(self, cells: &'a dyn Cells) -> Sources<'a> {
        Sources { cells, ..self }
    }

    /// These rows for a list.
    pub fn with_rows(self, rows: &'a dyn Rows) -> Sources<'a> {
        Sources {
            rows: Some(rows),
            ..self
        }
    }

    pub(crate) fn cells(&self) -> &'a dyn Cells {
        self.cells
    }

    /// The rows of a list, or `None` when the owner gave none: a list then takes no event and keeps its selection as it was (a list never changes its count without rows).
    pub(crate) fn rows(&self) -> Option<&'a dyn Rows> {
        self.rows
    }
}
