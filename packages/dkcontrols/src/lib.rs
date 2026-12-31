//! How a knob turns: [`TurnCurve`] (the rule from encoder counts to a step of the value, a normal and a coarse [`TurnStep`]) and [`KnobMotion`] (the per-knob state that applies it).
//! And the interaction layer on top of the stock key events: [`ControlEvent`] the behaviours [`ListCursor`], [`ScrollView`], [`DialogResult`], [`PagePeek`], [`TextField`], [`SidePanel`] [`TrackToggle`] and [`CellPage`], each with its [`Chord`] list, and the [`Focus`] chain that routes an event to the focused one. The zoom and scroll of a sample view is [`SampleViewport`], and `viewport_abi` is its C calls.
//! What a knob steps through: [`is_choice`] says whether a parameter is a list or a picker rather than a number, [`narrow_number`] a number that can be a list of modes.
//! Pure `no_std`: no firmware types and no service state.
#![no_std]

mod cell_action;
mod cell_page;
mod cells;
mod char_set;
mod choice;
mod chord;
mod chord_sink;
#[cfg(test)]
mod chord_walk;
mod component;
mod component_action;
mod component_id;
mod control;
mod control_event;
mod dialog_action;
mod dialog_result;
mod event_flags;
pub mod feel;
mod focus;
mod focus_error;
mod frame_window;
mod input_event;
mod key_timing;
mod knob_motion;
mod list_action;
mod list_cursor;
mod page_peek;
mod panel_action;
mod panel_side;
mod peek_action;
mod route_result;
mod rows;
mod sample_viewport;
mod scroll_action;
mod scroll_view;
mod side_panel;
mod sources;
mod text_action;
mod text_field;
mod toggle_action;
mod track_toggle;
mod turn_curve;
mod turn_step;
mod value_unit;
pub mod viewport_abi;
mod viewport_fault;
mod viewport_reading;

pub use cell_action::CellAction;
pub use cell_page::{CellPage, CELLS_PER_ENCODER_PAGE, PAGE_KEYS, VALUE_PEEK_MS};
pub use cells::{Cell, CellKind, Cells, NoCells};
pub use char_set::{char_step, BLANK, CHAR_SET_A};
pub use choice::{is_choice, narrow_number};
pub use chord::{checked_chords, Chord};
pub use chord_sink::ChordSink;
pub use component::{Component, TextSlot, FOCUS_TEXT};
pub use component_action::ComponentAction;
pub use component_id::ComponentId;
pub use control::{Control, KEY_SLOTS};
pub use control_event::ControlEvent;
pub use dialog_action::{DialogAction, DialogStep};
pub use dialog_result::DialogResult;
pub use event_flags::EventFlags;
pub use feel::{curve_of_feel, FEEL_STEPPED};
pub use focus::{Focus, FOCUS_CAPACITY, FOCUS_TEXTS, FOCUS_WORDS};
pub use focus_error::FocusError;
pub use frame_window::FrameWindow;
pub use input_event::{control_event, control_of_key};
pub use key_timing::{
    DOUBLE_WINDOW_TICKS, FIRST_REPEAT_TICKS, HOLD_TICKS, KEY_TICK_NANOS, LONG_HOLD_TICKS,
    REPEAT_INTERVAL_TICKS,
};
pub use knob_motion::{KnobMotion, SETTLE_BLOCKS};
pub use list_action::ListAction;
pub use list_cursor::ListCursor;
pub use page_peek::PagePeek;
pub use panel_action::PanelAction;
pub use panel_side::PanelSide;
pub use peek_action::PeekAction;
pub use route_result::RouteResult;
pub use rows::Rows;
pub use sample_viewport::{SampleViewport, STATE_SIZE, STATE_VERSION, WORD_FULL};
pub use scroll_action::ScrollAction;
pub use scroll_view::ScrollView;
pub use side_panel::SidePanel;
pub use sources::Sources;
pub use text_action::TextAction;
pub use text_field::TextField;
pub use toggle_action::ToggleAction;
pub use track_toggle::{TrackToggle, CELLS_PER_PAGE};
pub use turn_curve::TurnCurve;
pub use turn_step::TurnStep;
pub use value_unit::ValueUnit;
pub use viewport_fault::{ViewportFault, ViewportFaults};
pub use viewport_reading::ViewportReading;
