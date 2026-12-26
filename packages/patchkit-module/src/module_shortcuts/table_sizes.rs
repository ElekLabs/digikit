//! `TableSizes`: whether the reader of a module's tables can check each count against the byte size of its table.

/// Where the byte size of a table symbol comes from.
pub enum TableSizes<'a> {
    /// The symbol table of the object being packed: each table has a size there (`None`: the object does not say, which is refused).
    Object(&'a dyn Fn(&str) -> Option<u32>),
    /// A packed file: it has no symbol sizes, and its counts were checked when it was packed.
    Packed,
}
