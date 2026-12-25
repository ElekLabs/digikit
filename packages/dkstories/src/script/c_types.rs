//! The C layout of `sdk/stories/script.h`: the types a story file declares its script with and the state the player hands back.
use std::ffi::c_void;

/// `dk_story_step.kind`: one input event.
pub const STEP_EVENT: u32 = 1;
/// `dk_story_step.kind`: the block clock moves on by `blocks`.
pub const STEP_ADVANCE: u32 = 2;
/// `dk_story_step.kind`: the user completes the chord `blocks` of the script's `chords` (the shortcuts matcher reports it to a page that waits for one).
pub const STEP_CAPTURE: u32 = 3;
/// `dk_story_step.kind`: the user answers the stock confirm the page asked, YES when `blocks` is 1 and NO when 0.
pub const STEP_ANSWER: u32 = 4;
/// `dk_story_step.kind`: from here on the SHORTCUTS source saves no change, for reason `blocks` (`dk_story_refusal`).
pub const STEP_REFUSE: u32 = 5;

/// `dk_story_script.component`: the MODULES browser of the device (`dkrt-menu-list`'s `Browser`, as the C view drives it).
pub const SCRIPT_LIST: u32 = 1;
/// `dk_story_script.component`: a parameter page of cells.
pub const SCRIPT_CELLS: u32 = 2;
/// `dk_story_script.component`: a track toggle screen (`pages`, `on_mask`).
pub const SCRIPT_TOGGLE: u32 = 4;
/// `dk_story_script.component`: a scroll view (`scroll_rows`, `scroll_fit`).
pub const SCRIPT_SCROLL: u32 = 5;
/// `dk_story_script.component`: the SHORTCUTS page over the sample source (`dkrt-menu-list`'s `ShortcutsPage` over its fake source).
pub const SCRIPT_SHORTCUTS: u32 = 6;
/// `dk_story_script.component`: the SHORTCUTS page over a source that cannot keep a change.
pub const SCRIPT_SHORTCUTS_READ_ONLY: u32 = 7;

/// `DK_FOCUS_NO_PAGE_KEY` of <dk/ui/controls/focus.h>: the page handles no parameter page key.
pub const NO_PAGE_KEY: u32 = 6;
/// `DK_STORY_CELLS_MAX` of script.h.
pub const CELLS_MAX: usize = 16;

/// `dk_input_event` of <dk/platform/input_event.h>.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct CEvent {
    pub kind: u32,
    pub control: u32,
    pub flags: u32,
    pub delta: i32,
    pub coarse: u32,
}

/// `dk_story_chord`: a hold key and a press key or a run of `count` consecutive keys.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct CChord {
    pub hold: u32,
    pub press: u32,
    pub count: u32,
}

/// `dk_story_step`.
#[repr(C)]
pub struct CStep {
    pub kind: u32,
    pub event: CEvent,
    pub blocks: u32,
}

/// `dk_cell` of <dk/ui/controls/focus.h>.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct CCell {
    pub is_choice: u32,
    pub min: i32,
    pub max: i32,
    pub value: i32,
    pub feel: u32,
}

/// `dk_story_entry`: one module of the list a LIST script browses.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct CListEntry {
    pub id: *const std::ffi::c_char,
    pub name: *const std::ffi::c_char,
}

/// `dk_story_script`.
#[repr(C)]
pub struct CScript {
    pub component: u32,
    pub entries: *const CListEntry,
    pub entry_count: u32,
    pub own_page_key: u32,
    pub cells: *const CCell,
    pub cell_count: u32,
    pub pages: u32,
    pub on_mask: u32,
    pub scroll_rows: u32,
    pub scroll_fit: u32,
    pub steps: *const CStep,
    pub step_count: u32,
    pub chords: *const CChord,
    pub chord_count: u32,
}

/// `dk_story_state`.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct CState {
    pub now: u32,
    pub handled: u32,
    pub selected: u32,
    pub page: u32,
    pub peeked: i32,
    pub changed: i32,
    pub page_taps: u32,
    pub key_peek: u32,
    pub panel: i32,
    pub top: u32,
    pub value: [i32; CELLS_MAX],
}

/// `dk_story_observe`.
pub type Observe = Option<extern "C" fn(*mut c_void, *const CState)>;
