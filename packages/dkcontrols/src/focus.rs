use crate::{Cells, Chord, Component, ComponentId, ControlEvent, FocusError, RouteResult};

/// The places of one view's focus chain.
pub const FOCUS_CAPACITY: usize = 8;

/// The 32-bit words of the state the C `dk_focus` reserves (`DK_FOCUS_WORDS` in `<dk/ui/controls/focus.h>`): the size of [`Focus`] on a 32-bit target, where the module's
/// state lives. A 64-bit host has wider fields; the provider's host test uses its own size.
#[cfg(target_pointer_width = "32")]
pub const FOCUS_WORDS: usize = 362;

// A change to the size of `Focus` stops the build of every 32-bit target until the header and this number follow it.
#[cfg(target_pointer_width = "32")]
const _: () = assert!(
    core::mem::size_of::<Focus>() == FOCUS_WORDS * 4 && core::mem::align_of::<Focus>() <= 4
);

/// The focus chain of one view (design-system.md "Focus"): the components the view declares, and which one has the focus. Owns the components and the focus; the module
/// reads the state it needs through [`get`](Focus::get) and acts on the actions [`route`](Focus::route) returns. Fixed capacity, no allocation, no clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Focus {
    components: [Option<Component>; FOCUS_CAPACITY],
    len: usize,
    focused: usize,
}

impl Focus {
    pub const fn new() -> Focus {
        Focus {
            components: [None; FOCUS_CAPACITY],
            len: 0,
            focused: 0,
        }
    }

    /// A focus of one component, which has the focus for good: the two-line setup of a view with one component.
    pub const fn single(component: Component) -> Focus {
        let mut focus = Focus::new();
        focus.components[0] = Some(component);
        focus.len = 1;
        focus
    }

    /// Declare a component; the first one added has the focus. Fails with [`FocusError::Full`] and changes nothing when all places are taken.
    pub fn add(&mut self, component: Component) -> Result<ComponentId, FocusError> {
        if self.len == FOCUS_CAPACITY {
            return Err(FocusError::Full);
        }
        self.components[self.len] = Some(component);
        self.len += 1;
        Ok(ComponentId((self.len - 1) as u8))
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
    pub fn set(&mut self, id: ComponentId) -> Result<(), FocusError> {
        if id.index() >= self.len {
            return Err(FocusError::NoComponent);
        }
        self.focused = id.index();
        Ok(())
    }

    /// The focus to the next component, wrapping to the first; the new holder.
    pub fn focus_next(&mut self) -> Result<ComponentId, FocusError> {
        self.step(1)
    }

    /// The focus to the previous component, wrapping to the last.
    pub fn focus_previous(&mut self) -> Result<ComponentId, FocusError> {
        self.step(self.len.saturating_sub(1))
    }

    fn step(&mut self, by: usize) -> Result<ComponentId, FocusError> {
        if self.len == 0 {
            return Err(FocusError::NoComponent);
        }
        self.focused = (self.focused + by) % self.len;
        Ok(ComponentId(self.focused as u8))
    }

    pub fn get(&self, id: ComponentId) -> Option<&Component> {
        self.components.get(id.index())?.as_ref()
    }

    pub fn get_mut(&mut self, id: ComponentId) -> Option<&mut Component> {
        self.components.get_mut(id.index())?.as_mut()
    }

    /// Step 1 of the routing order: the focused component's behaviour takes the event or leaves it. `seed` feeds a text component's random name; `cells` is what a
    /// cell component reads (use [`NoCells`](crate::NoCells) when there is none).
    pub fn route(&mut self, event: &ControlEvent, seed: u32, cells: &dyn Cells) -> RouteResult {
        let id = match self.focused() {
            Some(id) => id,
            None => return RouteResult::Unhandled,
        };
        let taken = self
            .get_mut(id)
            .and_then(|component| component.route(event, seed, cells));
        match taken {
            Some(action) => RouteResult::HandledBy(id, action),
            None => RouteResult::Unhandled,
        }
    }

    /// The chords of the focused component, for the shortcut scope seam (empty with no component).
    pub fn focused_chords(&self) -> &'static [Chord] {
        self.focused()
            .and_then(|id| self.get(id))
            .map_or(&[], Component::chords)
    }

    /// `elapsed_ms` passed since the last call: time reaches every component here, the focused or not.
    pub fn tick(&mut self, elapsed_ms: u32) {
        for component in self.components.iter_mut().flatten() {
            component.tick(elapsed_ms);
        }
    }
}

impl Default for Focus {
    fn default() -> Focus {
        Focus::new()
    }
}

#[cfg(test)]
mod tests;
