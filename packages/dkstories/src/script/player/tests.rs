use super::*;
use dkcontrols::FEEL_STEPPED;

/// The counts that wake a resting knob, and the counts of one step after that (README.md, "Key-script stories").
const WAKE: i32 = 8;
const ONE_STEP: i32 = 6;

fn cell(value: i32) -> CCell {
    CCell {
        is_choice: 0,
        min: 0,
        max: 127,
        value,
        feel: FEEL_STEPPED,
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
        own_page_key: NO_PAGE_KEY,
        cells: cells.as_ptr(),
        cell_count: cells.len() as u32,
        pages: 0,
        on_mask: 0,
        scroll_rows: 0,
        scroll_fit: 0,
        steps: std::ptr::null(),
        step_count: 0,
    }
}

#[test]
fn a_turn_writes_the_value_back_and_peeks_until_the_clock_passes_the_settle_periods() {
    let cells = [cell(100), cell(40)];
    let mut player = Player::new(&cells_script(&cells));
    player.step(&turn(1, WAKE));
    player.step(&turn(1, ONE_STEP));
    let shown = player.state();
    assert_eq!((shown.value[1], shown.peeked, shown.handled), (41, 1, 1));
    player.step(&advance(2 * 1500));
    assert_eq!(player.state().peeked, 1, "still turning after 2 s");
    player.step(&advance(3 * 1500));
    let ended = player.state();
    assert_eq!((ended.peeked, ended.value[1], ended.now), (-1, 41, 7500));
}

#[test]
fn an_encoder_with_no_cell_is_consumed_and_changes_nothing() {
    let cells = [cell(100)];
    let mut player = Player::new(&cells_script(&cells));
    player.step(&turn(3, WAKE));
    player.step(&turn(3, ONE_STEP));
    let state = player.state();
    assert_eq!((state.value[0], state.peeked, state.handled), (100, -1, 1));
}

fn key(control: u32, flags: u32) -> CStep {
    CStep {
        kind: STEP_EVENT,
        event: CEvent {
            kind: 1,
            control,
            flags,
            delta: 0,
            coarse: 0,
        },
        blocks: 0,
    }
}

#[test]
fn a_toggle_screen_switches_the_cell_of_its_page_and_keeps_the_state_across_pages() {
    use dkrt_sdk::{input::INPUT_FLAG_DOWN, keys};
    let mut script = cells_script(&[]);
    script.component = SCRIPT_TOGGLE;
    script.pages = 2;
    script.on_mask = 0b1;
    let mut player = Player::new(&script);
    player.step(&key(keys::TRIG1 + 2, INPUT_FLAG_DOWN));
    let first = player.state();
    assert_eq!((first.value[0], first.value[2], first.changed), (1, 1, 2));
    // the page changes: the cells shown are the second page's, and the first page's state stays
    player.step(&key(keys::DOWN, INPUT_FLAG_DOWN));
    assert_eq!(player.state().page, 1);
    // back on the first page the cell switched there is still on
    player.step(&key(keys::UP, INPUT_FLAG_DOWN));
    let back = player.state();
    assert_eq!((back.page, back.value[2]), (0, 1));
}
