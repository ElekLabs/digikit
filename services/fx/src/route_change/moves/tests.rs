//! The next move over rows and wanted routes: which effect goes first, and which waits.
use super::*;
use crate::effects::fixture::{effect, loaded, ROUTE_MASTER, ROUTE_SEND};

/// Effects of modules 0 and 1 in rows 0 and 1, each on a send bus when `true`.
fn two(first: bool, second: bool) -> Effects {
    let both = ROUTE_MASTER | ROUTE_SEND;
    loaded(&[
        (0, effect(0, b"test/a", both, ROUTE_MASTER, first)),
        (1, effect(1, b"test/b", both, ROUTE_MASTER, second)),
    ])
}

/// The owner and route of the next move when effect `a` and `b` are wanted on `wanted`.
fn next(moves: &Moves, effects: &Effects, cells: u32, wanted: [Route; 2]) -> Option<(u8, Route)> {
    match moves.next(effects, Some(cells), |e| wanted[e.module().record()]) {
        Next::Go(m) => Some((m.owner, m.route)),
        _ => None,
    }
}

const SWAP: [Route; 2] = [Route::Send, Route::Master];

/// Effect `a` wants the one send cell that `b` holds: `b` leaves first, then `a` takes it.
#[test]
fn a_swap_on_the_only_cell_moves_the_leaving_effect_first() {
    let mut moves = Moves::new();
    moves.due();
    assert_eq!(
        next(&moves, &two(false, true), 1, SWAP),
        Some((2, Route::Master))
    );
    moves.tried(2);
    assert_eq!(
        next(&moves, &two(false, false), 1, SWAP),
        Some((1, Route::Send))
    );
}

/// The leaving effect could not move (its reload was queued and it is still on the send bus): the one that wants the cell stays loaded, on the master.
#[test]
fn an_effect_waits_while_the_one_that_is_to_leave_the_cell_could_not() {
    let mut moves = Moves::new();
    moves.due();
    moves.tried(2);
    assert_eq!(
        moves.next(&two(false, true), Some(1), |e| SWAP[e.module().record()]),
        Next::Held
    );
    moves.hold();
    assert!(!moves.is_due(), "nothing to read until a cell may be free");
    moves.freed();
    assert!(moves.is_due());
    assert_eq!(
        next(&moves, &two(false, true), 2, SWAP),
        Some((1, Route::Send)),
        "a second cell is free"
    );
}

/// Every cell is held by an effect that wants it: the move is made and the load refuses it.
#[test]
fn an_effect_with_no_cell_to_get_is_moved_and_left_to_the_load() {
    let mut moves = Moves::new();
    moves.due();
    let both = [Route::Send, Route::Send];
    assert_eq!(
        next(&moves, &two(false, true), 1, both),
        Some((1, Route::Send))
    );
}

#[test]
fn nothing_moves_without_a_send_page_or_when_every_effect_is_where_it_is_wanted() {
    let mut moves = Moves::new();
    moves.due();
    assert_eq!(next(&moves, &two(true, false), 1, SWAP), None);
    let effects = two(false, false);
    assert_eq!(moves.next(&effects, None, |_| Route::Send), Next::Nothing);
}

#[test]
fn an_effect_moves_once_until_the_routes_are_due_again() {
    let mut moves = Moves::new();
    moves.due();
    moves.tried(1);
    moves.tried(1);
    let wanted = [Route::Send, Route::Master];
    assert_eq!(next(&moves, &two(false, false), 1, wanted), None);
    moves.due();
    assert_eq!(
        next(&moves, &two(false, false), 1, wanted),
        Some((1, Route::Send))
    );
}
