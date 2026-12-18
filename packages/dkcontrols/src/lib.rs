//! How a knob turns: [`TurnCurve`] (the rule from encoder counts to a step of the value, a normal and a coarse [`TurnStep`]) and [`KnobMotion`] (the per-knob state that applies it).
//! And the interaction layer on top of the stock key events: [`ControlEvent`] and the behaviours [`ListCursor`], [`DialogResult`], [`PagePeek`], [`TextField`], [`SidePanel`] and [`TrackToggle`], each with its [`Chord`] list. The zoom and scroll of a sample view is [`SampleViewport`], and `viewport_abi` is its C calls.
//! Pure `no_std`: no firmware types and no service state.
#![no_std]

mod char_set;
mod chord;
#[cfg(test)]
mod chord_walk;
mod control;
mod control_event;
mod dialog_action;
mod dialog_result;
mod event_flags;
mod frame_window;
mod key_timing;
mod knob_motion;
mod list_action;
mod list_cursor;
mod page_peek;
mod panel_action;
mod panel_side;
mod peek_action;
mod sample_viewport;
mod settle_clock;
mod side_panel;
mod text_action;
mod text_field;
mod toggle_action;
mod track_toggle;
mod turn_curve;
mod turn_step;
pub mod viewport_abi;
mod viewport_fault;
mod viewport_reading;

pub use char_set::{char_step, BLANK, CHAR_SET_A};
pub use chord::Chord;
pub use control::Control;
pub use control_event::ControlEvent;
pub use dialog_action::{DialogAction, DialogStep};
pub use dialog_result::DialogResult;
pub use event_flags::EventFlags;
pub use frame_window::FrameWindow;
pub use key_timing::{
    DOUBLE_WINDOW_TICKS, FIRST_REPEAT_TICKS, HOLD_TICKS, KEY_TICK_NANOS, LONG_HOLD_TICKS,
    REPEAT_INTERVAL_TICKS,
};
pub use knob_motion::KnobMotion;
pub use list_action::ListAction;
pub use list_cursor::ListCursor;
pub use page_peek::PagePeek;
pub use panel_action::PanelAction;
pub use panel_side::PanelSide;
pub use peek_action::PeekAction;
pub use sample_viewport::{SampleViewport, STATE_SIZE, STATE_VERSION, WORD_FULL};
pub use settle_clock::{SettleClock, SETTLE_PERIOD_MS};
pub use side_panel::SidePanel;
pub use text_action::TextAction;
pub use text_field::TextField;
pub use toggle_action::ToggleAction;
pub use track_toggle::{TrackToggle, CELLS_PER_PAGE};
pub use turn_curve::TurnCurve;
pub use turn_step::TurnStep;
pub use viewport_fault::{ViewportFault, ViewportFaults};
pub use viewport_reading::ViewportReading;
