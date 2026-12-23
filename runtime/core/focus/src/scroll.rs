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

/// `dk_focus_scroll_show`: the page has `count` rows, from its first row. Safe to repeat.
///
/// # Safety
/// `focus` is null (refused) or valid for the call.
pub unsafe fn scroll_show<H: Host>(host: &H, focus: *mut FocusState, component: i32, count: u32) {
    if let Some(scroll) = scroll_component(host, focus, component) {
        let fit = scroll.fit();
        scroll.set_content(count as usize, fit);
        scroll.to_top();
    }
}

/// `dk_focus_scroll_shown`: the rows the draw's box holds; the page keeps its first row, kept valid.
///
/// # Safety
/// `focus` is null (refused) or valid for the call.
pub unsafe fn scroll_shown<H: Host>(host: &H, focus: *mut FocusState, component: i32, rows: u32) {
    if let Some(scroll) = scroll_component(host, focus, component) {
        let count = scroll.count();
        scroll.set_content(count, rows as usize);
    }
}

/// `dk_focus_scroll_top`: the first row of the page, 0 for a refused call.
///
/// # Safety
/// `focus` is null (refused) or valid for the call.
pub unsafe fn scroll_top<H: Host>(host: &H, focus: *mut FocusState, component: i32) -> u32 {
    scroll_component(host, focus, component).map_or(0, |scroll| scroll.top() as u32)
}
