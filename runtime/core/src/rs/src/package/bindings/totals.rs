//! `Totals`: what one module adds to the limits the shortcuts hold for all modules together (`Directory::fits`).

/// The actions a module declares and its default key bindings, whether or not each binding will work.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Totals {
    pub(crate) actions: usize,
    pub(crate) keys: usize,
}
