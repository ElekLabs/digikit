//! `dk_story_script_play` of `sdk/stories/script.h`: the one entry a story file calls to play its script.
use super::c_types::{CScript, CState, Observe};
use super::player::Player;
use crate::story_clock;
use std::ffi::c_void;

/// Plays the first `steps` steps of `script` on a fresh player. `observe` (when not NULL) is called with the state before the first step and after each step, the story clock at the moment the
/// script has reached, as the device redraws on each event and time; `out` gets the last state, and the clock stays there for the draw that follows (the runner puts it back before the next story).
///
/// # Safety
/// `script` is a script of a story file (its tables static); `out` is writable; `observe` is NULL or a function that takes `arg` and a state.
#[no_mangle]
pub unsafe extern "C" fn dk_story_script_play(
    script: *const CScript,
    steps: u32,
    observe: Observe,
    arg: *mut c_void,
    out: *mut CState,
) {
    let script = &*script;
    assert!(
        steps <= script.step_count,
        "a story frame past the end of its script"
    );
    let all = std::slice::from_raw_parts(script.steps, script.step_count as usize);
    let mut player = Player::new(script);
    story_clock::set(player.now());
    let mut state = player.state();
    if let Some(observe) = observe {
        observe(arg, &state);
    }
    for step in &all[..steps as usize] {
        player.step(step);
        story_clock::set(player.now());
        state = player.state();
        if let Some(observe) = observe {
            observe(arg, &state);
        }
    }
    *out = state;
}
