/// One component of a [`Focus`](crate::Focus), by the order it was added.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ComponentId(pub(crate) u8);

impl ComponentId {
    pub const fn index(&self) -> usize {
        self.0 as usize
    }
}
