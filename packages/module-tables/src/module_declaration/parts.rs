//! [`Parts`]: what a placed [`super::ModuleDeclaration`] is made of.

use crate::Table;
use core::ptr::NonNull;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Parts {
    pub(crate) image: NonNull<u8>,
    pub(crate) base: u32,
    pub(crate) len: u32,
    pub(crate) tables: [Table; 4],
}
