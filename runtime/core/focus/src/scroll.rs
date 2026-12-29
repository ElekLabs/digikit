use crate::chord_push::ChordPush;
use crate::state::FocusState;
use crate::Host;
use dkcontrols::{Component, ComponentId, ScrollView};

/// What `dk_focus_add_scroll` returns for a refused call.
const NONE: i32 = -1;

/// The scroll component `component` of `focus`, or the refusal logged.
unsafe fn scroll_component<'a, H: Host>(
    host: &H,
    focus: *mut FocusState,
    component: i32,
) -> Option<&'a mut ScrollView> {
    let (focus, _) = FocusState::open(host, focus)?;
    let id = u8::try_from(component).ok().map(ComponentId::new);
    match id.and_then(|id| focus.get_mut(id)) {
        Some(Component::Scroll(scroll)) => Some(scroll),
        _ => {
            host.refused("dk_focus component", component as u32);
            None
        }
    }
}

/// `dk_focus_add_scroll`: declare a read-only page taller than the screen; the component's id, or `NONE` when the focus is full.
///
/// # Safety
/// `focus` is null (refused) or valid for the call.
pub unsafe fn add_scroll<H: Host>(host: &H, focus: *mut FocusState) -> i32 {
    let Some((focus, view)) = FocusState::open(host, focus) else {
        return NONE;
    };
    match focus.add(
        Component::Scroll(ScrollView::new()),
        &mut ChordPush::new(host, view),
    ) {
        Ok(id) => id.index() as i32,
        Err(_) => {
            host.refused("dk_focus full", 0);
            NONE
        }
    }
}

/// `dk_focus_scroll_set`: the page has `count` rows and the screen holds `fit` of them; the first row stays, kept valid. Called by the page's draw on every frame (package-internal: it is not an import).
///
/// # Safety
/// `focus` is null (refused) or valid for the call.
pub unsafe fn scroll_set<H: Host>(
    host: &H,
    focus: *mut FocusState,
    component: i32,
    count: u32,
    fit: u32,
) {
    if let Some(scroll) = scroll_component(host, focus, component) {
        scroll.set_content(count as usize, fit as usize);
    }
}

/// `dk_focus_scroll_to_top`: the page goes back to its first row. Safe to repeat.
///
/// # Safety
/// `focus` is null (refused) or valid for the call.
pub unsafe fn scroll_to_top<H: Host>(host: &H, focus: *mut FocusState, component: i32) {
    if let Some(scroll) = scroll_component(host, focus, component) {
        scroll.to_top();
    }
}

/// `dk_focus_scroll_top`: the first row of the page, 0 for a refused call (package-internal: read by the page's draw).
///
/// # Safety
/// `focus` is null (refused) or valid for the call.
pub unsafe fn scroll_top<H: Host>(host: &H, focus: *mut FocusState, component: i32) -> u32 {
    scroll_component(host, focus, component).map_or(0, |scroll| scroll.top() as u32)
}
