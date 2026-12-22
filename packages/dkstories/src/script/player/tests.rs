use super::*;

const DETENT: u32 = 0x100;

fn cell(value: i32) -> CCell {
    CCell {
        is_choice: 0,
        min: 0,
        max: 127,
        value,
        feel: DETENT,
    }
}

fn turn(encoder: u32, delta: i32) -> CStep {
    CStep {
        kind: STEP_EVENT,
        event: CEvent {
            kind: 2,
            control: encoder,
            flags: 0,
            delta,
            coarse: 0,
        },
        blocks: 0,
    }
}

fn advance(blocks: u32) -> CStep {
    CStep {
        kind: STEP_ADVANCE,
        event: CEvent {
            kind: 0,
            control: 0,
            flags: 0,
            delta: 0,
            coarse: 0,
        },
        blocks,
    }
}

fn cells_script(cells: &[CCell]) -> CScript {
    CScript {
        component: SCRIPT_CELLS,
        entries: std::ptr::null(),
        entry_count: 0,
        has_left: 0,
        has_right: 0,
        own_page_key: NO_PAGE_KEY,
        cells: cells.as_ptr(),
        cell_count: cells.len() as u32,
        steps: std::ptr::null(),
        step_count: 0,
        chords: std::ptr::null(),
        chord_count: 0,
    }
}

#[test]
fn a_turn_writes_the_value_back_and_peeks_until_the_clock_passes_the_settle_periods() {
    let cells = [cell(100), cell(40)];
    let mut player = Player::new(&cells_script(&cells));
    player.step(&turn(1, 5));
    let shown = player.state();
    assert_eq!((shown.value[1], shown.peeked, shown.handled), (45, 1, 1));
    player.step(&advance(2 * 1500));
    assert_eq!(player.state().peeked, 1, "still turning after 2 s");
    player.step(&advance(3 * 1500));
    let ended = player.state();
    assert_eq!((ended.peeked, ended.value[1], ended.now), (-1, 45, 7500));
}

#[test]
fn an_encoder_with_no_cell_is_consumed_and_changes_nothing() {
    let cells = [cell(100)];
    let mut player = Player::new(&cells_script(&cells));
    player.step(&turn(3, 5));
    let state = player.state();
    assert_eq!((state.value[0], state.peeked, state.handled), (100, -1, 1));
}
