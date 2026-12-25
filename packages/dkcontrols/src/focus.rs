use crate::{
    CellPage, Cells, Chord, ChordSink, Component, ComponentId, ControlEvent, FocusError,
    RouteResult, Sources, TextField, TextSlot, FOCUS_TEXT, KEY_SLOTS,
};

/// The default places of one view's focus chain: a typical view has one or two components.
pub const FOCUS_CAPACITY: usize = 4;

/// The default number of text fields of a focus.
pub const FOCUS_TEXTS: usize = 1;

/// The 32-bit words of the state the C `dk_focus` reserves for the Rust [`Focus`]: the size of the default `Focus` on wasm32, the larger of the two 32-bit layouts (a 64-bit host has
/// wider fields; ColdFire aligns a word to 2 bytes where wasm32 aligns it to 4, so its `Focus` is a few bytes smaller, which the reserve holds with room to spare). The number is declared once, in
/// `[focus]` of sdk/decl/ui.toml (`DK_FOCUS_WORDS` in <dk/ui/gen/focus_consts.h> is the same number). The `check-wasm` task of this crate builds it for wasm32 (CI has the target), where
/// the first assert below pins it to the real layout; the second keeps it a reserve every 32-bit build (the services build for ColdFire) fits in.
pub const FOCUS_WORDS: usize = dkrt_sdk::focus::FOCUS_WORDS as usize;

// A change to the size of `Focus` stops the wasm32 build until `DK_FOCUS_WORDS` in sdk/decl/ui.toml follows it (`mise run gen:modules`).
#[cfg(target_arch = "wasm32")]
const _: () = assert!(core::mem::size_of::<Focus>() == FOCUS_WORDS * 4);

#[cfg(target_pointer_width = "32")]
const _: () = assert!(
    core::mem::size_of::<Focus>() <= FOCUS_WORDS * 4 && core::mem::align_of::<Focus>() <= 4
);

/// The focus chain of one view (design-system.md "Focus"): the components the view declares, and which one has the focus. Owns the components, the focus and who took each held
/// key; the module reads the state it needs through [`get`](Focus::get) and acts on the actions [`route`](Focus::route) returns. Fixed
/// capacity (`N` components, `T` text fields), no allocation.
///
/// Push, not pull: every verb that changes which component has the focus pushes that component's [chords](Chord) to the [`ChordSink`] (the view pool's copy), so the pool
/// decides on a press without asking back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Focus<const N: usize = FOCUS_CAPACITY, const T: usize = FOCUS_TEXTS> {
    components: [Option<Component>; N],
    texts: [Option<TextField<FOCUS_TEXT>>; T],
    len: usize,
    focused: usize,
    /// Per held key: the component that took its press, as its index + 1 (0 for nobody).
    held: [u8; KEY_SLOTS],
}

impl<const N: usize, const T: usize> Focus<N, T> {
    /// `held` keeps a component as its index + 1 in a byte, and a text slot is a byte.
    const FITS_A_BYTE: () = assert!(N < 255 && T < 255, "a Focus holds fewer than 255 places");

    /// An empty focus; pushes the empty chord list.
    pub fn new(sink: &mut dyn ChordSink) -> Focus<N, T> {
        let () = Self::FITS_A_BYTE;
        let focus = Focus {
            components: [None; N],
            texts: [None; T],
            len: 0,
            focused: 0,
            held: [0; KEY_SLOTS],
        };
        focus.push(sink);
        focus
    }

    /// A focus of one component, which has the focus for good: the two-line setup of a view with one component. Fails only when `N` is 0.
    pub fn single(
        component: Component,
        sink: &mut dyn ChordSink,
    ) -> Result<Focus<N, T>, FocusError> {
        let mut focus = Focus::new(sink);
        focus.add(component, sink)?;
        Ok(focus)
    }

    /// Declare a component; the first one added has the focus. Fails and changes nothing with [`FocusError::Full`] when all places are taken, with [`FocusError::NoComponent`]
    /// when the component points at a text field this focus does not have (use [`add_text`](Focus::add_text)) or is a cells component (use [`add_cells`](Focus::add_cells)), and with [`FocusError::TextInUse`] when another component
    /// already uses that text field (two components would edit one text).
    pub fn add(
        &mut self,
        component: Component,
        sink: &mut dyn ChordSink,
    ) -> Result<ComponentId, FocusError> {
        // a cells component is declared with its cells, whose ranges are checked then (`add_cells`)
        if matches!(component, Component::Cells(_)) {
            return Err(FocusError::NoComponent);
        }
        self.insert(component, sink)
    }

    /// Declare a parameter page of `cells`: fails and changes nothing with [`FocusError::BadCell`] when a cell's range cannot fit its feel (the module's `cell` is wrong, found now and
    /// not at the first turn), and with [`FocusError::Full`] when all places are taken. The cells are read again on every event; only their ranges at this moment are checked, and a
    /// range that changes later is refused by the turn (`CellAction::BadRange`).
    pub fn add_cells(
        &mut self,
        page: CellPage,
        cells: &dyn Cells,
        sink: &mut dyn ChordSink,
    ) -> Result<ComponentId, FocusError> {
        if let Some(index) = (0..cells.count()).find(|&i| !cells.cell(i).fits()) {
            return Err(FocusError::BadCell(index));
        }
        self.insert(Component::Cells(page), sink)
    }

    fn insert(
        &mut self,
        component: Component,
        sink: &mut dyn ChordSink,
    ) -> Result<ComponentId, FocusError> {
        if self.len == N {
            return Err(FocusError::Full);
        }
        if let Component::Text(slot) = component {
            if self
                .texts
                .get(usize::from(slot.0))
                .is_none_or(Option::is_none)
            {
                return Err(FocusError::NoComponent);
            }
            if self.components[..self.len]
                .iter()
                .flatten()
                .any(|used| matches!(used, Component::Text(other) if *other == slot))
            {
                return Err(FocusError::TextInUse);
            }
        }
        self.components[self.len] = Some(component);
        self.len += 1;
        if self.len == 1 {
            self.push(sink);
        }
        Ok(ComponentId((self.len - 1) as u8))
    }

    /// Declare a text component holding `field`. Fails with [`FocusError::Full`] and changes nothing when all places or all text fields are taken.
    pub fn add_text(
        &mut self,
        field: TextField<FOCUS_TEXT>,
        sink: &mut dyn ChordSink,
    ) -> Result<ComponentId, FocusError> {
        let slot = self
            .texts
            .iter()
            .position(Option::is_none)
            .ok_or(FocusError::Full)?;
        if self.len == N {
            return Err(FocusError::Full);
        }
        self.texts[slot] = Some(field);
        match self.insert(Component::Text(TextSlot(slot as u8)), sink) {
            Ok(id) => Ok(id),
            Err(error) => {
                self.texts[slot] = None;
                Err(error)
            }
        }
    }

    pub const fn len(&self) -> usize {
        self.len
    }

    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// The component with the focus, if any.
    pub fn focused(&self) -> Option<ComponentId> {
        (self.len > 0).then_some(ComponentId(self.focused as u8))
    }

    /// Give `id` the focus.
    pub fn set(&mut self, id: ComponentId, sink: &mut dyn ChordSink) -> Result<(), FocusError> {
        if id.index() >= self.len {
            return Err(FocusError::NoComponent);
        }
        self.focused = id.index();
        self.push(sink);
        Ok(())
    }

    /// The focus to the next component, wrapping to the first; the new holder.
    pub fn focus_next(&mut self, sink: &mut dyn ChordSink) -> Result<ComponentId, FocusError> {
        self.step(1, sink)
    }

    /// The focus to the previous component, wrapping to the last.
    pub fn focus_previous(&mut self, sink: &mut dyn ChordSink) -> Result<ComponentId, FocusError> {
        self.step(self.len.saturating_sub(1), sink)
    }

    fn step(&mut self, by: usize, sink: &mut dyn ChordSink) -> Result<ComponentId, FocusError> {
        if self.len == 0 {
            return Err(FocusError::NoComponent);
        }
        self.focused = (self.focused + by) % self.len;
        self.push(sink);
        Ok(ComponentId(self.focused as u8))
    }

    /// The one place the chords of the focused component go out.
    fn push(&self, sink: &mut dyn ChordSink) {
        sink.set_chords(self.focused_chords(), self.focused_modal());
    }

    pub fn get(&self, id: ComponentId) -> Option<&Component> {
        self.components.get(id.index())?.as_ref()
    }

    pub fn get_mut(&mut self, id: ComponentId) -> Option<&mut Component> {
        self.components.get_mut(id.index())?.as_mut()
    }

    /// The field of a text component.
    pub fn text(&self, id: ComponentId) -> Option<&TextField<FOCUS_TEXT>> {
        match self.get(id)? {
            Component::Text(slot) => self.texts.get(usize::from(slot.0))?.as_ref(),
            _ => None,
        }
    }

    pub fn text_mut(&mut self, id: ComponentId) -> Option<&mut TextField<FOCUS_TEXT>> {
        match self.components.get(id.index())?.as_ref()? {
            Component::Text(slot) => self.texts.get_mut(usize::from(slot.0))?.as_mut(),
            _ => None,
        }
    }

    /// Step 1 of the routing order: a component's behaviour takes the event or leaves it. `now` is the block clock reading (`dk_time_blocks`): the knob motions of the cells and of a list
    /// settle themselves from it, so nothing ticks a focus. `seed` feeds a text component's random name; `sources` is what the kinds of component read from the owner's memory (the cells of a cell page, the rows of a list)
    /// (use [`Sources::none`] when there is none).
    ///
    /// - A turn, and the first press of a key, go to the focused component. A press nobody takes is unhandled.
    /// - The repeats and the release of a key go to the component that took its press, even if the focus moved meanwhile (a behaviour takes every event of a key it took
    ///   on the press: the contract of [`Chord`]). A release whose press nobody took is unhandled, whoever has the focus now.
    pub fn route(
        &mut self,
        now: u32,
        event: &ControlEvent,
        seed: u32,
        sources: &Sources,
    ) -> RouteResult {
        let Some(slot) = event.control().key_slot() else {
            return self.offer(now, self.focused(), event, seed, sources);
        };
        if event.first_press() {
            let result = self.offer(now, self.focused(), event, seed, sources);
            self.held[slot] = match result {
                RouteResult::HandledBy(id, _) => id.0 + 1,
                RouteResult::Unhandled => 0,
            };
            return result;
        }
        let holder = self.held[slot];
        if !event.down() {
            self.held[slot] = 0;
        }
        match holder {
            0 => RouteResult::Unhandled,
            held => self.offer(now, Some(ComponentId(held - 1)), event, seed, sources),
        }
    }

    fn offer(
        &mut self,
        now: u32,
        id: Option<ComponentId>,
        event: &ControlEvent,
        seed: u32,
        sources: &Sources,
    ) -> RouteResult {
        let Some(id) = id else {
            return RouteResult::Unhandled;
        };
        let taken = self
            .components
            .get_mut(id.index())
            .and_then(Option::as_mut)
            .and_then(|component| component.route(now, event, seed, sources, &mut self.texts));
        match taken {
            Some(action) => RouteResult::HandledBy(id, action),
            None => RouteResult::Unhandled,
        }
    }

    /// The chords of the focused component (empty with no component): what [`ChordSink`] gets.
    pub fn focused_chords(&self) -> &'static [Chord] {
        self.focused()
            .and_then(|id| self.get(id))
            .map_or(&[], Component::chords)
    }

    /// Whether the focused component is modal.
    pub fn focused_modal(&self) -> bool {
        self.focused()
            .and_then(|id| self.get(id))
            .is_some_and(Component::modal)
    }
}

#[cfg(test)]
mod tests;
