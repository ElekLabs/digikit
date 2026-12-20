use dkcontrols::{CellAction, Control, ControlEvent, EventFlags, PeekAction};
use dkrt_sdk::input::{INPUT_ENCODER, INPUT_KEY};

/// `dk_input_event` of <dk/platform/input_event.h>.
#[repr(C)]
pub struct CEvent {
    pub(crate) kind: u32,
    pub(crate) control: u32,
    pub(crate) flags: u32,
    pub(crate) delta: i32,
    pub(crate) coarse: u32,
}

impl CEvent {
    /// The behaviour's event, or `None` for an event no component acts on (another kind, an encoder the page has no role for).
    pub(crate) fn control_event(&self) -> Option<ControlEvent> {
        match self.kind {
            INPUT_KEY => Some(ControlEvent::key(
                Control::from_key(self.control),
                EventFlags::from_bits(self.flags as u8),
            )),
            INPUT_ENCODER => Some(ControlEvent::turn(
                Control::from_encoder(self.control)?,
                self.delta,
                self.coarse != 0,
                false,
            )),
            _ => None,
        }
    }
}

/// `dk_route` of focus.h: what `dk_focus_route` did with an event.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct CRoute {
    pub(crate) handled: u32,
    pub(crate) component: i32,
    pub(crate) kind: u32,
    pub(crate) action: u32,
    pub(crate) arg0: i32,
    pub(crate) arg1: i32,
}

/// `DK_COMPONENT_CELLS` of focus.h.
const KIND_CELLS: u32 = 1;
/// `DK_FOCUS_CELLS_*` of focus.h, the actions of a cells component.
const CELLS_CHANGED: u32 = 1;
const CELLS_PAGE_CHANGED: u32 = 2;
const CELLS_PAGE_KEY: u32 = 3;
const CELLS_CONSUMED: u32 = 4;
/// `arg0` of `DK_FOCUS_CELLS_PAGE_KEY`.
const KEY_NEXT_PAGE: i32 = 1;
const KEY_PEEK_START: i32 = 2;
const KEY_PEEK_END: i32 = 3;

impl CRoute {
    /// An event nobody took: `handled` 0 and the rest zero.
    pub(crate) fn unhandled() -> CRoute {
        CRoute::default()
    }

    /// What a cells component reported for `component`. `BadRange` and `Unhandled` are not here: the first is a refusal, the second is `unhandled()`.
    pub(crate) fn cells(component: usize, action: CellAction) -> Option<CRoute> {
        let (action, arg0, arg1) = match action {
            CellAction::Changed { cell, value } => (CELLS_CHANGED, cell as i32, value),
            CellAction::PageChanged => (CELLS_PAGE_CHANGED, 0, 0),
            CellAction::PageKey(PeekAction::NextPage) => (CELLS_PAGE_KEY, KEY_NEXT_PAGE, 0),
            CellAction::PageKey(PeekAction::PeekStart) => (CELLS_PAGE_KEY, KEY_PEEK_START, 0),
            CellAction::PageKey(PeekAction::PeekEnd) => (CELLS_PAGE_KEY, KEY_PEEK_END, 0),
            CellAction::PageKey(PeekAction::None) | CellAction::Consumed => (CELLS_CONSUMED, 0, 0),
            CellAction::BadRange { .. } | CellAction::Unhandled => return None,
        };
        Some(CRoute {
            handled: 1,
            component: component as i32,
            kind: KIND_CELLS,
            action,
            arg0,
            arg1,
        })
    }
}
