use super::input_event::InputEvent;
use super::page::NativePage;
use super::state::State;
use super::surface::Surface;
use super::table::PageTable;
use super::view::{Content, View};

/// The encoder event as the firmware delivers it: `control` is the 1-based encoder (word at `+0xc`), `delta` (`+0x10`) and `coarse` (byte at `+0x14`).
pub struct Event {
    pub control: u32,
    pub delta: i32,
    pub coarse: bool,
    /// FUNC is held (core/input's capture), which the firmware's event does not say.
    pub func: bool,
}

/// 0 lets the stock edit run (one native PARAM edit), 1 consumes the event. A LOCAL binding calls the content's input callback with the page state and invalidates the view;
/// an unused encoder on a native page is consumed so it cannot edit a hidden parameter.
pub fn turn<S: Surface>(
    table: &PageTable,
    view: &impl View,
    event: &Event,
    content: &mut impl Content<S>,
) -> u32 {
    match table.selected(view) {
        Some(page) => turn_page(page, view, event, content),
        None => 0,
    }
}

/// `turn` for a page the caller took out of the table (the content may call back into whatever holds the table).
pub fn turn_page<S: Surface>(
    page: &NativePage,
    view: &impl View,
    event: &Event,
    content: &mut impl Content<S>,
) -> u32 {
    let encoder = event.control.wrapping_sub(1);
    if encoder >= 8 {
        return 0;
    }
    for b in page.bindings().iter() {
        if b[0] != 0 && b[2] == encoder {
            if b[0] == 1 {
                return 0;
            }
            let state = State::read(view, page, view.track());
            let ran = content.input(
                page,
                &state,
                &InputEvent::encoder(b[1], event.delta, event.coarse, event.func),
            );
            if ran {
                view.invalidate();
            }
            return u32::from(ran);
        }
    }
    1
}

#[cfg(test)]
mod tests;
