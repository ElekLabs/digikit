use crate::{checked_chords, Chord, Control, ControlEvent, DialogAction, DialogStep, EventFlags};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Confirm { trig_passes: bool },
    Choice { count: usize, vertical: bool },
}

/// The key behaviour of the confirm and choice windows (finding 202 section 3, **[V]**). The two differ in the order of close and callback, and the order is the order of the
/// returned steps: Confirm closes, then calls back; Choice calls back, then closes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DialogResult {
    kind: Kind,
    index: usize,
}

impl DialogResult {
    /// The chords of a confirm window: YES and NO taps. It swallows every other key, which is its own modality and not listed (design-system.md section 15).
    pub const CONFIRM_CHORDS: &'static [Chord] = checked_chords(&[
        Chord::new(Control::Yes, EventFlags::TAP, 0),
        Chord::new(Control::No, EventFlags::TAP, 0),
    ]);

    /// The chords of a vertical choice (a test walks the key space against the list). FUNC events are the view's, not the window's.
    pub const VERTICAL_CHOICE_CHORDS: &'static [Chord] = checked_chords(&[
        Chord::new(
            Control::Up,
            EventFlags::DOWN,
            EventFlags::REPEAT | EventFlags::FUNC,
        ),
        Chord::new(
            Control::Down,
            EventFlags::DOWN,
            EventFlags::REPEAT | EventFlags::FUNC,
        ),
        Chord::new(Control::Yes, EventFlags::TAP, EventFlags::FUNC),
        Chord::new(Control::LevelPush, EventFlags::TAP, EventFlags::FUNC),
        Chord::new(Control::No, EventFlags::TAP, EventFlags::FUNC),
    ]);

    /// The chords of a horizontal choice.
    pub const HORIZONTAL_CHOICE_CHORDS: &'static [Chord] = checked_chords(&[
        Chord::new(
            Control::Left,
            EventFlags::DOWN,
            EventFlags::REPEAT | EventFlags::FUNC,
        ),
        Chord::new(
            Control::Right,
            EventFlags::DOWN,
            EventFlags::REPEAT | EventFlags::FUNC,
        ),
        Chord::new(Control::Yes, EventFlags::TAP, EventFlags::FUNC),
        Chord::new(Control::LevelPush, EventFlags::TAP, EventFlags::FUNC),
        Chord::new(Control::No, EventFlags::TAP, EventFlags::FUNC),
    ]);

    /// A confirm window. TRIG keys pass on only when `trig_passes` (the ctor flag of the stock window); everything else is swallowed.
    pub const fn confirm(trig_passes: bool) -> DialogResult {
        DialogResult {
            kind: Kind::Confirm { trig_passes },
            index: 0,
        }
    }

    /// A choice of `count` entries, navigated with UP/DOWN when `vertical`, else LEFT/RIGHT.
    pub const fn choice(count: usize, vertical: bool) -> DialogResult {
        DialogResult {
            kind: Kind::Choice { count, vertical },
            index: 0,
        }
    }

    /// The chords of this window, by its kind.
    pub const fn chords(&self) -> &'static [Chord] {
        match self.kind {
            Kind::Confirm { .. } => Self::CONFIRM_CHORDS,
            Kind::Choice { vertical: true, .. } => Self::VERTICAL_CHOICE_CHORDS,
            Kind::Choice {
                vertical: false, ..
            } => Self::HORIZONTAL_CHOICE_CHORDS,
        }
    }

    /// The highlighted entry of a choice.
    pub const fn index(&self) -> usize {
        self.index
    }

    pub fn handle(&mut self, event: &ControlEvent) -> DialogAction {
        match self.kind {
            Kind::Confirm { trig_passes } => match event.control() {
                Control::Yes if event.tap() => {
                    DialogAction::Steps(DialogStep::Close, Some(DialogStep::Confirmed(true)))
                }
                Control::No if event.tap() => {
                    DialogAction::Steps(DialogStep::Close, Some(DialogStep::Confirmed(false)))
                }
                Control::Trig(_) if trig_passes => DialogAction::Unhandled,
                _ => DialogAction::Swallowed,
            },
            Kind::Choice { count, vertical } => {
                // finding 202 section 3: the stock choice sends FUNC to the View default, so FUNC events are not the window's
                if event.func() {
                    return DialogAction::Unhandled;
                }
                let (back, forward) = if vertical {
                    (Control::Up, Control::Down)
                } else {
                    (Control::Left, Control::Right)
                };
                let control = event.control();
                if control == back || control == forward {
                    // first press only, clamped, no wrap
                    if !event.first_press() {
                        return DialogAction::Swallowed;
                    }
                    let last = count.saturating_sub(1);
                    let next = if control == forward {
                        (self.index + 1).min(last)
                    } else {
                        self.index.saturating_sub(1)
                    };
                    if next == self.index {
                        return DialogAction::Swallowed;
                    }
                    self.index = next;
                    return DialogAction::Moved(next);
                }
                match control {
                    Control::Yes | Control::LevelPush if event.tap() && count > 0 => {
                        DialogAction::Steps(DialogStep::Chosen(self.index), Some(DialogStep::Close))
                    }
                    Control::No if event.tap() => DialogAction::Steps(DialogStep::Close, None),
                    _ => DialogAction::Swallowed,
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
