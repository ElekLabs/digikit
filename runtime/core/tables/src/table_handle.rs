use dkrt_abi::package::PackageId;

/// What `CoreApi::table` hands a provider: the table's place in the image and the package that opened it. The handle is a non-negative `i32` on the wire, so a refusal (a negative
/// status) is never one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TableHandle(u32);

impl TableHandle {
    pub(crate) fn new(owner: PackageId, index: usize) -> TableHandle {
        TableHandle((owner.0 as u32) << 8 | index as u32 & 0xff)
    }

    /// The handle a service passes back (`u32` from the wire).
    pub fn from_wire(word: u32) -> TableHandle {
        TableHandle(word)
    }

    /// The wire value.
    pub fn to_wire(self) -> u32 {
        self.0
    }

    /// The package that opened the table: the owner of every row the handle writes.
    pub fn owner(self) -> PackageId {
        PackageId((self.0 >> 8) as u8)
    }

    pub(crate) fn index(self) -> usize {
        (self.0 & 0xff) as usize
    }

    /// Whether the word is one `new` can make (no stray bits).
    pub(crate) fn valid(self) -> bool {
        self.0 >> 16 == 0
    }
}
