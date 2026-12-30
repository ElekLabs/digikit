/// One component of a [`Focus`](crate::Focus), by the order it was added.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ComponentId(pub(crate) u8);

impl ComponentId {
    /// The component at `index`, as `Focus::add` numbered it (a caller that holds the number, as the C glue's `dk_component` does); `Focus::get` answers `None` for one that was never added.
    pub const fn new(index: u8) -> ComponentId {
        ComponentId(index)
    }

    pub const fn index(&self) -> usize {
        self.0 as usize
    }
}
