use crate::list::CBrowserView;
use crate::{CCells, Host};
use core::mem::size_of;
use dkcontrols::{
    CellAction, Control, ControlEvent, EventFlags, ListAction, PanelAction, PeekAction,
    ScrollAction,
};
use dkrt_sdk::focus::{COMPONENT_CELLS, COMPONENT_LIST, COMPONENT_PANEL, COMPONENT_SCROLL, FOCUS_CELLS_CHANGED, FOCUS_CELLS_CONSUMED, FOCUS_CELLS_PAGE_CHANGED, FOCUS_CELLS_PAGE_KEY, FOCUS_LIST_ADJUSTED, FOCUS_LIST_BACK, FOCUS_LIST_CONSUMED, FOCUS_LIST_MOVED, FOCUS_LIST_PICKED, FOCUS_PANEL_CONSUMED, FOCUS_PANEL_LEAVE, FOCUS_PANEL_MOVED, FOCUS_PANEL_PICKED, FOCUS_SCROLL_BACK, FOCUS_SCROLL_CONSUMED, FOCUS_SCROLL_MOVED};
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

/// `arg0` of `DK_FOCUS_CELLS_PAGE_KEY`.
const KEY_NEXT_PAGE: i32 = 1;
const KEY_PEEK_START: i32 = 2;
const KEY_PEEK_END: i32 = 3;

impl CRoute {
    /// What a list component reported for `component`. `Adjusted` (LEFT and RIGHT: a list of rows has no value to adjust) is reported on the first press of the key, with the signed amount in
    /// `arg0` (a module opens a panel on it); its repeats are consumed; `Unhandled` is `unhandled()`.
    pub(crate) fn list(component: usize, action: ListAction, first_press: bool) -> Option<CRoute> {
        // if-let chains, not a `match`: see `CRoute::cells`
        let (action, arg0) = if action == ListAction::Moved {
            (FOCUS_LIST_MOVED, 0)
        } else if let ListAction::Picked(row) = action {
            (FOCUS_LIST_PICKED, row as i32)
        } else if action == ListAction::Back {
            (FOCUS_LIST_BACK, 0)
        } else if action == ListAction::Unhandled {
            return None;
        } else if let (ListAction::Adjusted(by), true) = (action, first_press) {
            (FOCUS_LIST_ADJUSTED, by)
        } else {
            (FOCUS_LIST_CONSUMED, 0)
        };
        Some(CRoute {
            handled: 1,
            component: component as i32,
            kind: COMPONENT_LIST,
            action,
            arg0,
            arg1: 0,
        })
    }

    /// What a panel component reported for `component`; `Unhandled` is `unhandled()`.
    pub(crate) fn panel(component: usize, action: PanelAction) -> Option<CRoute> {
        let (action, arg0) = if action == PanelAction::Moved {
            (FOCUS_PANEL_MOVED, 0)
        } else if let PanelAction::Picked(row) = action {
            (FOCUS_PANEL_PICKED, row as i32)
        } else if action == PanelAction::Leave {
            (FOCUS_PANEL_LEAVE, 0)
        } else if action == PanelAction::Unhandled {
            return None;
        } else {
            (FOCUS_PANEL_CONSUMED, 0)
        };
        Some(CRoute {
            handled: 1,
            component: component as i32,
            kind: COMPONENT_PANEL,
            action,
            arg0,
            arg1: 0,
        })
    }

    /// What a scroll component reported for `component`; `Unhandled` is `unhandled()`.
    pub(crate) fn scroll(component: usize, action: ScrollAction) -> Option<CRoute> {
        let action = if action == ScrollAction::Moved {
            FOCUS_SCROLL_MOVED
        } else if action == ScrollAction::Back {
            FOCUS_SCROLL_BACK
        } else if action == ScrollAction::Unhandled {
            return None;
        } else {
            FOCUS_SCROLL_CONSUMED
        };
        Some(CRoute {
            handled: 1,
            component: component as i32,
            kind: COMPONENT_SCROLL,
            action,
            arg0: 0,
            arg1: 0,
        })
    }

    /// An event nobody took: `handled` 0 and the rest zero.
    pub(crate) fn unhandled() -> CRoute {
        CRoute::default()
    }

    /// What a cells component reported for `component`. `BadRange` and `Unhandled` are not here: the first is a refusal, the second is `unhandled()`.
    pub(crate) fn cells(component: usize, action: CellAction) -> Option<CRoute> {
        // if-let chains, not a `match`: a dense match becomes a PC-relative jump table, which is not ColdFire code
        let (action, arg0, arg1) = if let CellAction::Changed { cell, value } = action {
            (FOCUS_CELLS_CHANGED, cell as i32, value)
        } else if let CellAction::PageChanged = action {
            (FOCUS_CELLS_PAGE_CHANGED, 0, 0)
        } else if let CellAction::PageKey(PeekAction::NextPage) = action {
            (FOCUS_CELLS_PAGE_KEY, KEY_NEXT_PAGE, 0)
        } else if let CellAction::PageKey(PeekAction::PeekStart) = action {
            (FOCUS_CELLS_PAGE_KEY, KEY_PEEK_START, 0)
        } else if let CellAction::PageKey(PeekAction::PeekEnd) = action {
            (FOCUS_CELLS_PAGE_KEY, KEY_PEEK_END, 0)
        } else if let CellAction::PageKey(PeekAction::None) | CellAction::Consumed = action {
            (FOCUS_CELLS_CONSUMED, 0, 0)
        } else {
            return None;
        };
        Some(CRoute {
            handled: 1,
            component: component as i32,
            kind: COMPONENT_CELLS,
            action,
            arg0,
            arg1,
        })
    }
}

/// `dk_focus_sources` of focus.h: what the module's own memory gives `dk_focus_route` for the kind of component that has the focus. Made by the header's one constructor, which writes `size`; the
/// glue reads nothing else of a struct whose `size` is below the first version, and a field it does not know (a newer module's) is not read.
#[repr(C)]
pub struct Sources {
    size: u32,
    cells: *const CCells,
    /// The rows of a list (`dk_browser_view`).
    rows: *const CBrowserView,
}

impl Sources {
    /// The bytes of the first version of the struct: the least `size` a module may pass.
    const V1_SIZE: u32 = size_of::<Sources>() as u32;

    /// The sources of a module with these `cells` and `rows` (either may be null): what the header's `dk_focus_sources_make` writes.
    pub const fn new(cells: *const CCells, rows: *const CBrowserView) -> Sources {
        Sources {
            size: Self::V1_SIZE,
            cells,
            rows,
        }
    }

    /// The sources at `at`; the refusal is logged (null, or a `size` below the first version, which is checked before any other field is read) and the result is `None`.
    ///
    /// # Safety
    /// `at` is null (refused) or valid for reads of `size_of::<u32>()` bytes, and of `size` bytes when `size` covers the first version.
    pub(crate) unsafe fn read<'a, H: Host>(host: &H, at: *const Sources) -> Option<&'a Sources> {
        if at.is_null() {
            host.refused("dk_focus no src", 0);
            return None;
        }
        // `size` is the first word of every version: it is read alone, so a smaller struct is not read past its end
        let size = at.cast::<u32>().read();
        if size < Self::V1_SIZE {
            host.refused("dk_focus src size", size);
            return None;
        }
        Some(&*at)
    }

    /// The cells of the module, or null when it gave none.
    pub(crate) fn cells(&self) -> *const CCells {
        self.cells
    }

    /// The rows of the module's list, or null when it gave none.
    pub(crate) fn rows(&self) -> *const CBrowserView {
        self.rows
    }
}
