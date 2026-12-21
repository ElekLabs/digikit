//! Where a [`ListCursor`](super::ListCursor) lands in a list with rows that cannot be selected (headers): pure functions over a `selectable` predicate.

/// The first row from `from` (itself included) in the direction `down` that is selectable and inside `0..count`, or `None`.
fn scan(
    from: usize,
    down: bool,
    count: usize,
    selectable: &impl Fn(usize) -> bool,
) -> Option<usize> {
    let mut row = from;
    while row < count {
        if selectable(row) {
            return Some(row);
        }
        if down {
            row += 1;
        } else if row == 0 {
            return None;
        } else {
            row -= 1;
        }
    }
    None
}

/// The selectable row nearest to `row`: `row`, else the next one after it, else the last one before it, else (none at all) `row`.
pub(super) fn nearest(row: usize, count: usize, selectable: &impl Fn(usize) -> bool) -> usize {
    scan(row, true, count, selectable)
        .or_else(|| scan(row, false, count, selectable))
        .unwrap_or(row)
}

/// Where a move from `selected` to `target` in the direction `down` ends: `target` when it is selectable, else the first selectable row beyond it in that direction, else the first
/// back towards `selected` (excluded, so a move never goes the other way), else `selected` (the move finds nothing and the selection stays).
pub(super) fn landing(
    selected: usize,
    target: usize,
    down: bool,
    count: usize,
    selectable: &impl Fn(usize) -> bool,
) -> usize {
    let found =
        scan(target, down, count, selectable).or_else(|| scan(target, !down, count, selectable));
    match found {
        Some(row) if row != selected && (row > selected) == down => row,
        _ => selected,
    }
}
