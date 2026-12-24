//! [`GaugeRow`]: one row of a gauge page (HEALTH, MEMORY): a label, a value text, and a bar when the figure is a share of a limit.

/// The bytes of a label and of a value, their NUL included.
pub const LABEL_BYTES: usize = 20;
pub const VALUE_BYTES: usize = 16;

/// `dkm_gauge` of `dkm_pages.h`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct GaugeRow {
    pub(crate) label: crate::RowText<LABEL_BYTES>,
    pub(crate) value: crate::RowText<VALUE_BYTES>,
    /// The bar is `level` of `max`; no bar when `max` is 0.
    pub(crate) level: u32,
    pub(crate) max: u32,
}

impl GaugeRow {
    pub const BLANK: GaugeRow = GaugeRow {
        label: crate::RowText::EMPTY,
        value: crate::RowText::EMPTY,
        level: 0,
        max: 0,
    };

    pub fn label(&self) -> &str {
        self.label.as_str()
    }

    pub fn value(&self) -> &str {
        self.value.as_str()
    }

    /// The bar's level and maximum, none for a figure that is no share of a limit.
    pub fn bar(&self) -> Option<(u32, u32)> {
        (self.max != 0).then_some((self.level, self.max))
    }
}

/// The rows of a page as they are made: `out` holds what fits, the rest is dropped.
pub(crate) struct Gauges<'r> {
    out: &'r mut [GaugeRow],
    count: usize,
}

impl<'r> Gauges<'r> {
    pub(crate) fn new(out: &'r mut [GaugeRow]) -> Gauges<'r> {
        Gauges { out, count: 0 }
    }

    pub(crate) fn count(&self) -> usize {
        self.count
    }

    /// A row labelled `label` with its value written by `value`; returns it so that a bar can be set.
    pub(crate) fn row(
        &mut self,
        label: &[u8],
        value: impl FnOnce(&mut crate::RowText<VALUE_BYTES>),
    ) -> Option<&mut GaugeRow> {
        let row = self.out.get_mut(self.count)?;
        self.count += 1;
        *row = GaugeRow::BLANK;
        row.label.push(label);
        value(&mut row.value);
        Some(row)
    }
}
