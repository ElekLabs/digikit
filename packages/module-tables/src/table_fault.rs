//! [`TableFault`]: why a table does not read.

use crate::Fault;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TableFault<E> {
    /// The count does not read as a number.
    Count(Fault),
    /// A count over the caller's most: the count.
    OverLimit(u32),
    /// The first entry's size does not read as a number.
    Size(Fault),
    /// The caller's judgement of the size and count.
    Refused(E),
    /// The entries do not all lie inside the image.
    NotWhole,
}
