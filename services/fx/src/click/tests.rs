use super::*;

const ENC1: u32 = 41;
const VIEW: usize = 0x1000;
const FIRST: u32 = 200;
const OWNER: u8 = 3;

fn press(c: &mut Clicks, enc: u32) -> Option<u32> {
    c.key(VIEW, ENC1 + enc, F_PRESS)
}

fn release(c: &mut Clicks, enc: u32) -> Option<u32> {
    c.key(VIEW, ENC1 + enc, F_RELEASE)
}

/// Effect row 1 of module 3: knob 0 has a callback, knob 1 has none.
fn armed() -> Clicks {
    let mut c = Clicks::new();
    c.bind_encoders(ENC1);
    let mut a = [Action::default(); FX_KNOBS];
    a[0] = Action {
        callback: 0x4400_0100,
        arg: 7,
    };
    c.set_row(1, OWNER, &a);
    c
}

/// The code of word `j` of effect row `k`.
fn code(k: usize, j: usize) -> i32 {
    (FIRST as usize + k * fxpage::ROW_WORDS + j) as i32
}

#[test]
fn a_click_on_a_knob_with_an_action_runs_it_once_with_its_argument() {
    let mut c = armed();
    assert_eq!(press(&mut c, 0), None);
    assert_eq!(release(&mut c, 0), Some(0));
    c.queue(FIRST, code(1, 0));
    let click = c.take_click().expect("queued");
    assert_eq!(
        click.action(),
        Action {
            callback: 0x4400_0100,
            arg: 7
        }
    );
    assert_eq!(c.take_click(), None, "one run per click");
}

#[test]
fn a_press_with_a_turn_is_a_coarse_step_not_a_click() {
    let mut c = armed();
    press(&mut c, 0);
    c.turn(VIEW, 1);
    assert_eq!(release(&mut c, 0), None);
}

#[test]
fn only_knobs_of_this_service_with_an_action_queue_a_click() {
    let mut c = armed();
    c.queue(FIRST, code(1, 1));
    assert_eq!(c.take_click(), None, "knob without an action");
    c.queue(FIRST, code(0, 0));
    assert_eq!(c.take_click(), None, "a row with no effect");
    c.queue(FIRST, FIRST as i32 - 1);
    assert_eq!(c.take_click(), None, "a stock code below the rows");
    c.queue(FIRST, code(1, fxpage::ROW_WORDS - 1));
    assert_eq!(c.take_click(), None, "MIX has no action");
}

#[test]
fn without_any_action_the_hooks_do_nothing() {
    let mut c = Clicks::new();
    c.bind_encoders(ENC1);
    assert!(!c.is_armed());
    press(&mut c, 0);
    assert_eq!(release(&mut c, 0), None);
}

#[test]
fn the_flow_of_param_set_lasts_from_the_click_until_the_next_input() {
    let mut c = armed();
    assert_eq!(c.target(0), Err(E_STATE), "no click yet");
    c.queue(FIRST, code(1, 0));
    c.take_click().unwrap();
    assert_eq!(c.target(2), Ok((1, 2)));
    assert_eq!(c.target(fxpage::ROW_WORDS as u32 - 1), Ok((1, 7)), "MIX may be set");
    assert_eq!(c.target(fxpage::ROW_WORDS as u32), Err(E_ARG));
    c.key(VIEW, 5, F_PRESS);
    assert_eq!(c.target(0), Err(E_STATE), "the page got a key");
    c.queue(FIRST, code(1, 0));
    c.take_click().unwrap();
    c.turn(VIEW, 3);
    assert_eq!(c.target(0), Err(E_STATE), "the page got a turn");
}

#[test]
fn the_module_that_goes_takes_its_actions_its_click_and_its_flow() {
    let mut c = armed();
    c.queue(FIRST, code(1, 0));
    c.forget_owner(OWNER);
    assert_eq!(c.take_click(), None, "the queued click of the module is dropped");
    assert!(!c.is_armed());
    let mut c = armed();
    c.queue(FIRST, code(1, 0));
    c.take_click().unwrap();
    c.forget_owner(OWNER);
    assert_eq!(c.target(0), Err(E_STATE));
    let mut c = armed();
    c.forget_owner(OWNER + 1);
    assert!(c.is_armed(), "another module's going leaves the row");
}

#[test]
fn a_code_maps_to_its_row_and_word() {
    assert_eq!(fxpage::row_word(FIRST, code(2, 3)), Some((2, 3)));
    assert_eq!(fxpage::row_word(FIRST, -1), None);
    assert_eq!(fxpage::row_word(FIRST, code(MAX_FX, 0)), None);
}
