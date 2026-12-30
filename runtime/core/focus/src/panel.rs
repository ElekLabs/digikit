use crate::chord_push::ChordPush;
use crate::state::FocusState;
use crate::Host;
use dkcontrols::{Component, ComponentId, PanelSide, SidePanel};

/// What `dk_focus_add_panel` returns for a refused call.
const NONE: i32 = -1;

/// The panel component `component` of `focus`, or the refusal logged.
unsafe fn panel_component<'a, H: Host>(
    host: &H,
    focus: *mut FocusState,
    component: i32,
) -> Option<&'a mut SidePanel> {
    let (focus, _) = FocusState::open(host, focus)?;
    let id = u8::try_from(component).ok().map(ComponentId::new);
    match id.and_then(|id| focus.get_mut(id)) {
        Some(Component::Panel(panel)) => Some(panel),
        _ => {
            host.refused("dk_focus component", component as u32);
            None
        }
    }
}

/// `dk_focus_add_panel`: declare a side panel on `side` (0 left, 1 right); the component's id, or `NONE` when refused (a side that is not 0 or 1, a full focus). The panel has no focus until the
/// module moves it there ([`set_focus`](crate::set_focus)).
///
/// # Safety
/// `focus` is null (refused) or valid for the call.
pub unsafe fn add_panel<H: Host>(host: &H, focus: *mut FocusState, side: u32) -> i32 {
    let Some((focus, view)) = FocusState::open(host, focus) else {
        return NONE;
    };
    let side = if side == 0 {
        PanelSide::Left
    } else if side == 1 {
        PanelSide::Right
    } else {
        host.refused("dk_focus panel side", side);
        return NONE;
    };
    match focus.add(
        Component::Panel(SidePanel::new(side)),
        &mut ChordPush::new(host, view),
    ) {
        Ok(id) => id.index() as i32,
        Err(_) => {
            host.refused("dk_focus full", 0);
            NONE
        }
    }
}

/// `dk_focus_panel_show`: the panel shows `count` rows with the cursor on `row` (clamped). Safe to repeat.
///
/// # Safety
/// `focus` is null (refused) or valid for the call.
pub unsafe fn panel_show<H: Host>(
    host: &H,
    focus: *mut FocusState,
    component: i32,
    count: u32,
    row: u32,
) {
    if let Some(panel) = panel_component(host, focus, component) {
        panel.show(count as usize, row as usize);
    }
}

/// `dk_focus_panel_shown`: the rows the draw's box holds.
///
/// # Safety
/// `focus` is null (refused) or valid for the call.
pub unsafe fn panel_shown<H: Host>(host: &H, focus: *mut FocusState, component: i32, rows: u32) {
    if let Some(panel) = panel_component(host, focus, component) {
        panel.set_visible(rows as usize);
    }
}

/// `dk_focus_panel_selected`: the row of the panel's cursor, 0 for a refused call.
///
/// # Safety
/// `focus` is null (refused) or valid for the call.
pub unsafe fn panel_selected<H: Host>(host: &H, focus: *mut FocusState, component: i32) -> u32 {
    panel_component(host, focus, component).map_or(0, |panel| panel.selected() as u32)
}

/// `dk_focus_panel_top`: the first row in the panel's window, 0 for a refused call.
///
/// # Safety
/// `focus` is null (refused) or valid for the call.
pub unsafe fn panel_top<H: Host>(host: &H, focus: *mut FocusState, component: i32) -> u32 {
    panel_component(host, focus, component).map_or(0, |panel| panel.top() as u32)
}
