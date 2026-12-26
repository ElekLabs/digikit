//! `TableReason`: why a table of a module does not read. Which table it is, and what else can be wrong with its entries, is the caller's business.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::package::bindings) enum TableReason {
    /// A table without its count, a count or a first entry that cannot be read, or entries that do not lie whole inside the image.
    NotWhole,
    /// A count over the caller's limit.
    OverLimit,
    /// A stride (the `size` of the first entry) under the least an entry has.
    BadStride,
}
