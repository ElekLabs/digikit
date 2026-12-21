//! Feel: the role table (below) and the digikit feels of a cell (`curve_of_feel`).
//!
//! The feel table: how a turn steps a module parameter: for each device and each role (the `DK_ROW_*` value of the parameter), the stock encoder's class,
//! the factors of the counts and the module words of a stock unit (`[modules.feel.roles]` of the device files, docs/findings/201-stock-encoder-filter.md). `Steps::set` resolves
//! a row's curve here once. The role, not the stock row the module row copies for its storage, chooses the feel.
use crate::{TurnCurve, TurnStep};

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

/// The digikit feels of a cell that have no stock role (`DK_FEEL_DETENT`, `DK_FEEL_CHOICE`, `DK_FEEL_SWITCH` of <dk/ui/controls/focus.h>, which declares them): the one map from the
/// C word to the curve, so the glue of a `dk_cell` and a host player resolve a feel the same way.
pub const FEEL_DETENT: u32 = 0x100;
pub const FEEL_CHOICE: u32 = 0x101;
pub const FEEL_SWITCH: u32 = 0x102;

/// The counts one step of a choice takes (`DK_FEEL_CHOICE`: one step per three detents).
const CHOICE_COUNTS: i32 = 3;

/// The curve of a digikit feel, or `None` for a word that is not one (a stock `DK_ROW_*` role resolves through the device files' feel tables, finding 201, which the caller has).
pub fn curve_of_feel(feel: u32) -> Option<TurnCurve> {
    if feel == FEEL_DETENT {
        Some(TurnCurve::detent())
    } else if feel == FEEL_CHOICE {
        Some(TurnCurve::choice(CHOICE_COUNTS))
    } else if feel == FEEL_SWITCH {
        Some(TurnCurve::switch())
    } else {
        None
    }
}

#[cfg(test)]
mod tests;
