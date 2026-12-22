//! [`TextPage`]: the one owner of the scroll position of a read-only text page (`DK_UI_TEXT_PAGE`), in the system package (the one copy of the scroll view). A page is a scroll view, never a list with a hidden cursor: the first step moves the page, it
//! rests at both ends, and the level knob moves it by the list's feel. The behaviour is the [`ScrollView`] of dkcontrols; this type adds the one decision core/ui needs, which events the page takes
//! and which go to the firmware's own view handler (NO closes the page, the rest of the keys are the stock ones).

use dkcontrols::{control_event, Control, ControlEvent, ScrollAction, ScrollView, TurnCurve};
use dkrt_sdk::input::INPUT_KEY;

/// What the page did with an event; the values are the `UI_TEXT_*` of `abi.toml`, which core/ui reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum TextStep {
    /// Not the page's: the firmware's handler gets the event.
    Unhandled = 0,
    /// The page moved: draw it again.
    Moved = 1,
    /// Taken, and nothing moved (an end of the page, the repeat of a key).
    Consumed = 2,
}

const _: () = assert!(TextStep::Unhandled as u32 == dkrt_sdk::UI_TEXT_UNHANDLED);
const _: () = assert!(TextStep::Moved as u32 == dkrt_sdk::UI_TEXT_MOVED);
const _: () = assert!(TextStep::Consumed as u32 == dkrt_sdk::UI_TEXT_CONSUMED);

/// The scroll state of one text page. The package keeps no page of its own: core/ui keeps this in a slot of the menu record ([`crate::TextSlot`]) and passes the slot on every call.
pub struct TextPage {
    scroll: ScrollView,
}

impl TextPage {
    /// A page of no rows, at its top.
    pub fn new() -> TextPage {
        TextPage {
            scroll: ScrollView::new(TurnCurve::stock_list()),
        }
    }

    /// The page is `count` rows and the screen holds `fit`; the top stays, kept valid. Safe to call on every draw.
    pub fn set_rows(&mut self, count: usize, fit: usize) {
        self.scroll.set_content(count, fit);
    }

    /// Back to the first row.
    pub fn to_top(&mut self) {
        self.scroll.to_top();
    }

    /// The first row shown.
    pub fn top(&self) -> usize {
        self.scroll.top()
    }

    /// A firmware key: `key` the logical key of its panel code, `flags` the firmware's flag bits of the event.
    pub fn key(&mut self, now: u32, key: u32, flags: u32) -> TextStep {
        match control_event(INPUT_KEY, key, flags, 0, false) {
            Some(event) => self.handle(now, &event),
            None => TextStep::Unhandled,
        }
    }

    /// A turn of the level encoder by `delta` counts, `coarse` when the encoder is pushed.
    pub fn turn(&mut self, now: u32, delta: i32, coarse: bool) -> TextStep {
        self.handle(
            now,
            &ControlEvent::turn(Control::Level, delta, coarse, coarse),
        )
    }

    fn handle(&mut self, now: u32, event: &ControlEvent) -> TextStep {
        let control = event.control();
        // NO is the firmware handler's: it closes the page on the release, with the view's own close path.
        if control == Control::No {
            return TextStep::Unhandled;
        }
        let action = self.scroll.handle(now, event);
        // compares, not a `match`: a match over the variants compiles to a jump table, which the ColdFire image check refuses
        if action == ScrollAction::Moved {
            TextStep::Moved
        } else if action == ScrollAction::Consumed {
            TextStep::Consumed
        } else {
            TextStep::Unhandled
        }
    }
}

impl Default for TextPage {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests;
