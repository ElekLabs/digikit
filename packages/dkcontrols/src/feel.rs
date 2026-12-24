//! Feel: the role table (below) and the feel word of a cell (`curve_of_feel`).
//!
//! The feel table: how a turn steps a module parameter: for each device and each role (the `DK_ROW_*` value of the parameter), the stock encoder's class,
//! the factors of the counts and the module words of a stock unit (`[modules.feel.roles]` of the device files, docs/findings/201-stock-encoder-filter.md). `Steps::set` resolves
//! a row's curve here once. The role, not the stock row the module row copies for its storage, chooses the feel.
use crate::{TurnCurve, TurnStep};
use dkrt_sdk::rows::ROW_ONOFF;

mod tables;

/// Every device's table has one row for each declared role (`DK_ROW_*`), so a role added to the declaration without its feel rows (or the reverse) fails to build.
const _: () = {
    let mut i = 0;
    while i < tables::DEVICES.len() {
        assert!(tables::DEVICES[i].rows.len() == dkrt_sdk::rows::ROW_COUNT);
        i += 1;
    }
};

/// One part of a class in the generated form: accel, divisor, step and the x256 flag.
type Part = (i32, i32, i32, bool);

/// The feel of one role.
pub(crate) struct FeelRow {
    nolock: bool,
    normal: Part,
    coarse: Part,
    mult: i32,
    coarse_mult: i32,
    word_scale: i32,
}

/// The feel rows of one device.
pub(crate) struct FeelDevice {
    device: u32,
    /// One row for each role, in the order of the `DK_ROW_*` values.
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
        .with_word_scale(self.word_scale)
    }
}

/// The curve of role `row` (a `DK_ROW_*` value) on `device`; `None` for a device the device files give no feel or a role past the table (`patchkit gen` refuses a device that
/// lacks a role).
pub fn curve(device: u32, row: u32) -> Option<TurnCurve> {
    let d = tables::DEVICES.iter().find(|d| d.device == device)?;
    d.rows.get(row as usize).map(FeelRow::curve)
}

/// `DK_FEEL_STEPPED` of <dk/ui/controls/focus.h>: the stock stepped feel over a value in plain integers.
pub const FEEL_STEPPED: u32 = dkrt_sdk::focus::FEEL_STEPPED;

/// The stock stepped feel of `device` (class D of finding 201, the class of its on/off and small stepped parameters) over a value in plain integers. It is read from the
/// `DK_ROW_ONOFF` row of the feel table, so its numbers have one source.
pub fn stepped(device: u32) -> Option<TurnCurve> {
    curve(device, ROW_ONOFF).map(TurnCurve::in_integers)
}

// The arm for 0x100 to 0x102 in `curve_of_feel` goes at runtime 0.21.0: the build at that MINOR fails here until the arm and this line are removed.
const _: () = assert!(
    dkrt_sdk::RUNTIME_VERSION < 0x00_15_00,
    "remove the 0x100..=0x102 arm of curve_of_feel"
);

/// The curve of the feel word of a `dk_cell` on `device`: [`FEEL_STEPPED`], an older code of it or a `DK_ROW_*` role; `None` for anything else. The one map, so the glue of a `dk_cell` and a host
/// player resolve a feel the same way.
pub fn curve_of_feel(device: u32, feel: u32) -> Option<TurnCurve> {
    match feel {
        // 0x100 to 0x102 are feel codes of runtime 0.20.3: a module built with them still loads. Accepted until 0.21.0.
        0x100..=0x102 | FEEL_STEPPED => stepped(device),
        role => curve(device, role),
    }
}

#[cfg(test)]
mod tests;
