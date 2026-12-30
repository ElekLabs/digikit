//! Which rows of a reference count towards a limit, and the worst of them. One rule for every row.

use super::super::row::Row;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Noise {
    Click,
    Zipper,
}

/// Why `row` does not count for `noise`; `None` when it does. `declared` is the reason the knob table gives: the movement makes
/// new sound by design, or takes effect only at a new note.
pub(crate) fn excluded<'a>(row: &Row, declared: Option<&'a str>, noise: Noise) -> Option<&'a str> {
    let (click_hidden, zipper_hidden) = row.blind();
    let hidden = match noise {
        Noise::Click => click_hidden,
        Noise::Zipper => zipper_hidden,
    };
    row.unjudged()
        .or(row.pitch.then_some("pitch knob"))
        .or(hidden.then_some("the resting sound hides it"))
        .or(declared)
}

/// The highest level that the movement adds among the rows that count, with the index of its row.
pub(crate) fn worst<'a>(
    rows: impl Iterator<Item = (&'a Row, Option<&'a str>)>,
    noise: Noise,
) -> Option<(usize, f64)> {
    rows.enumerate()
        .filter(|(_, (row, declared))| excluded(row, *declared, noise).is_none())
        .filter_map(|(index, (row, _))| {
            let faults = row.faults?;
            let fault = match noise {
                Noise::Click => faults.click,
                Noise::Zipper => faults.zipper,
            };
            fault.added().then_some((index, fault.moving_db))
        })
        .max_by(|a, b| a.1.total_cmp(&b.1))
}

#[cfg(test)]
mod tests;
