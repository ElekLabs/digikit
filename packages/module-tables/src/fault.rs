//! [`Fault`]: why a read of a module did not give a value.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fault {
    /// The bytes do not all lie inside the image, or the address cannot be read there.
    Outside,
    /// A number was expected and a relocation makes the word a pointer.
    Pointer,
    /// A pointer to an import: it names nothing of the module.
    Import,
    /// A word that is not 0 and is no pointer (no relocation): its value.
    Bare(u32),
    /// A text with no end within its length, or before the end of the image.
    NoEnd,
    /// A pointer where a function was expected, to something that is none: the address.
    NotCode(u32),
}
