//! The machines service's own table of how a turn steps a stock parameter row: for each device and each stock row a module parameter can copy, the stock encoder's
//! class and the factors of the counts (`[modules.feel]` of the device files, docs/findings/201-stock-encoder-filter.md). `Steps::set` resolves a row's curve here once.
use dkcontrols::{TurnCurve, TurnStep};

mod tables;

/// One part of a class in the generated form: accel, divisor, step and the x256 flag.
type Part = (i32, i32, i32, bool);

/// The feel of one stock row.
pub(crate) struct FeelRow {
    code: u32,
    nolock: bool,
    normal: Part,
    coarse: Part,
    mult: i32,
    coarse_mult: i32,
}

/// The feel rows of one device.
pub(crate) struct FeelDevice {
    device: u32,
    rows: &'static [FeelRow],
}

impl FeelRow {
    fn curve(&self) -> TurnCurve {
        let part = |p: Part| TurnStep::new(p.0, p.1, p.2, p.3);
        TurnCurve::new(
            self.nolock,
            part(self.normal),
            part(self.coarse),
            self.mult,
            self.coarse_mult,
        )
    }
}

/// The curve of the stock row `code` on `device`; `None` for a device or a row the device files give no feel.
pub(crate) fn curve(device: u32, code: u32) -> Option<TurnCurve> {
    let d = tables::DEVICES.iter().find(|d| d.device == device)?;
    d.rows.iter().find(|r| r.code == code).map(FeelRow::curve)
}
