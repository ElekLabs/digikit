//! The page's keys: the list's stock behaviour, YES to record, NO to cancel, FUNC + NO to reset, YES and NO on the confirm.

use super::{Mode, ShortcutsPage};
use crate::shortcuts::{BindingSource, PageAction};
use dkcontrols::{Control, ControlEvent, DialogAction, DialogStep, ListAction};

impl<S: BindingSource> ShortcutsPage<S> {
    /// One input event at the block clock reading `now`. Route a raw event through `dkcontrols::control_event` first (the one key map).
    pub fn input(&mut self, now: u32, event: &ControlEvent) -> PageAction {
        let mode = self.mode;
        if let Mode::Capturing(_) = mode {
            // the source swallows the chords it captures; of the rest, NO cancels and the page takes every key
            return if event.control() == Control::No && event.tap() {
                self.end_capture()
            } else {
                PageAction::Consumed
            };
        }
        if let Mode::Confirming {
            action,
            keys,
            mut dialog,
        } = mode
        {
            return match dialog.handle(event) {
                DialogAction::Steps(_, Some(DialogStep::Confirmed(true))) => {
                    self.save(action, keys);
                    PageAction::Changed
                }
                DialogAction::Steps(_, Some(DialogStep::Confirmed(false))) => {
                    self.mode = Mode::Browsing;
                    PageAction::Changed
                }
                _ => PageAction::Consumed,
            };
        }
        self.browse(now, event)
    }

    fn browse(&mut self, now: u32, event: &ControlEvent) -> PageAction {
        // FUNC + NO resets the row; the list would take it as NO. Acts on the release, takes the press with it.
        if event.control() == Control::No && event.func() && (event.down() || event.tap()) {
            if event.tap() {
                return self.reset_selected();
            }
            return PageAction::Consumed;
        }
        match self.cursor.handle(now, event) {
            ListAction::Moved => {
                self.anchor = self.selected_action();
                PageAction::Moved
            }
            ListAction::Back => PageAction::Close,
            ListAction::Picked(_) => self.record_selected(),
            ListAction::Adjusted(_) | ListAction::Consumed => PageAction::Consumed,
            ListAction::Unhandled => PageAction::Unhandled,
        }
    }

    /// YES on an action: the source captures the next chord. A header has nothing to record.
    fn record_selected(&mut self) -> PageAction {
        let Some(id) = self.selected_action() else {
            return PageAction::Consumed;
        };
        self.source.capture_next();
        self.mode = Mode::Capturing(id);
        PageAction::Changed
    }

    /// FUNC + NO on an action with keys of the user's: the module's default again. A row with its default keys is left alone.
    fn reset_selected(&mut self) -> PageAction {
        match self.selected_action() {
            Some(id) if self.selected_is_changed() => {
                self.reset(id);
                PageAction::Changed
            }
            _ => PageAction::Consumed,
        }
    }
}
