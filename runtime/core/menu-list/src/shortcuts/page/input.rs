//! The page's keys: the list's stock behaviour on each level, YES or RIGHT to open a module, YES to record an action (only when the source can keep a change), NO to cancel or to go back, FUNC + NO to reset. While a confirm is pending the page takes every key.

use super::{Level, Mode, ShortcutsPage, SCOPES};
use crate::shortcuts::{ActionId, BindingSource, Chord, PageAction, Refused};
use dkcontrols::{Control, ControlEvent, ListAction};

impl<S: BindingSource> ShortcutsPage<S> {
    /// One input event at the block clock reading `now`. Route a raw event through `dkcontrols::control_event` first (the one key map).
    pub fn input(&mut self, now: u32, event: &ControlEvent) -> PageAction {
        // the line about what was not done stays until the next key or turn, not until the release of the key that asked for it
        if matches!(
            self.mode,
            Mode::Refused | Mode::NotSaved(_) | Mode::SaveProject
        ) && (event.down() || !event.tap())
        {
            self.mode = Mode::Browsing;
        }
        let mode = self.mode;
        if let Mode::Capturing(_) = mode {
            // the source swallows the chords it captures; of the rest, NO cancels and the page takes every key
            return if event.control() == Control::No && event.tap() {
                self.end_capture()
            } else {
                PageAction::Consumed
            };
        }
        if let Mode::Confirming { .. } = mode {
            // the stock confirm is open and takes the keys; the answer comes through `answer`
            return PageAction::Consumed;
        }
        if let Mode::Choosing { action, chord } = mode {
            return self.choose(now, event, action, chord);
        }
        self.browse(now, event)
    }

    /// The question where to save: YES saves to the row under the cursor, NO drops the captured keys. The page takes every key.
    fn choose(
        &mut self,
        now: u32,
        event: &ControlEvent,
        action: ActionId,
        chord: Chord,
    ) -> PageAction {
        let choice = self.scopes.route(now, event);
        if choice == ListAction::Moved {
            PageAction::Moved
        } else if choice == ListAction::Back {
            self.mode = Mode::Browsing;
            PageAction::Changed
        } else if let ListAction::Picked(row) = choice {
            match SCOPES.get(row) {
                Some(&(scope, _)) => {
                    self.save(action, chord, scope);
                    PageAction::Changed
                }
                None => PageAction::Consumed,
            }
        } else {
            PageAction::Consumed
        }
    }

    fn browse(&mut self, now: u32, event: &ControlEvent) -> PageAction {
        // FUNC + NO resets the row; the list would take it as NO. Acts on the release, takes the press with it.
        if self.source.can_change()
            && event.control() == Control::No
            && event.func()
            && (event.down() || event.tap())
        {
            if event.tap() {
                return self.reset_selected();
            }
            return PageAction::Consumed;
        }
        match self.level {
            Level::Modules => self.browse_modules(now, event),
            Level::Actions => self.browse_actions(now, event),
        }
    }

    fn browse_modules(&mut self, now: u32, event: &ControlEvent) -> PageAction {
        // if-chains, not `match`: a match over the list's actions compiles to a jump table in the code section, which the ColdFire image check refuses
        let action = self.modules.route(now, event);
        if action == ListAction::Moved {
            self.module_anchor = self.selected_module();
            PageAction::Moved
        } else if action == ListAction::Back {
            PageAction::Close
        } else if let ListAction::Picked(module) = action {
            self.open_module(module)
        } else if matches!(action, ListAction::Adjusted(by) if by > 0 && !event.func()) {
            // RIGHT opens the module as YES does; FUNC + RIGHT is the list's bigger step, not ours
            let module = self.modules.selected();
            self.open_module(module)
        } else if action == ListAction::Unhandled {
            PageAction::Unhandled
        } else {
            PageAction::Consumed
        }
    }

    fn open_module(&mut self, module: usize) -> PageAction {
        self.open(module);
        PageAction::Changed
    }

    fn browse_actions(&mut self, now: u32, event: &ControlEvent) -> PageAction {
        // if-chains, not `match`: see `browse_modules`
        let action = self.actions.route(now, event);
        if action == ListAction::Moved {
            self.anchor = self.selected_action();
            PageAction::Moved
        } else if action == ListAction::Back {
            self.close();
            PageAction::Changed
        } else if matches!(action, ListAction::Picked(_)) {
            self.record_selected()
        } else if action == ListAction::Unhandled {
            PageAction::Unhandled
        } else {
            PageAction::Consumed
        }
    }

    /// YES on an action: the source captures the next chord.
    fn record_selected(&mut self) -> PageAction {
        let Some(id) = self.selected_action().filter(|_| self.source.can_change()) else {
            return PageAction::Consumed;
        };
        self.mode = match self.source.capture_next(id) {
            Ok(()) => Mode::Capturing(id),
            Err(Refused) => Mode::Refused,
        };
        PageAction::Changed
    }

    /// FUNC + NO on an action with keys of the user's: the module's default again. A row with its default keys, and a module, are left alone.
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
