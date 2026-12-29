use crate::chord_push::ChordPush;
use crate::state::FocusState;
use crate::Host;
use dkcontrols::ComponentId;

/// `dk_focus_set`: give component `component` the focus (its chords go to the view pool). Refused when there is no such component. Safe to repeat.
///
/// # Safety
/// `focus` is null (refused) or valid for the call.
pub unsafe fn set_focus<H: Host>(host: &H, focus: *mut FocusState, component: i32) {
    let Some((focus, view)) = FocusState::open(host, focus) else {
        return;
    };
    let id = u8::try_from(component).ok().map(ComponentId::new);
    if id.is_none_or(|id| focus.set(id, &mut ChordPush::new(host, view)).is_err()) {
        host.refused("dk_focus component", component as u32);
    }
}

/// `dk_focus_focused`: the component that has the focus, or -1 when there is none or the call is refused.
///
/// # Safety
/// `focus` is null (refused) or valid for the call.
pub unsafe fn focused<H: Host>(host: &H, focus: *mut FocusState) -> i32 {
    FocusState::open(host, focus)
        .and_then(|(focus, _)| focus.focused())
        .map_or(-1, |id| id.index() as i32)
}
