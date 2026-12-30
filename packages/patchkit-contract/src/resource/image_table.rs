//! `ImageTable`: one platform table an image of one device can have, and how its rows are sized.

/// One `[[table]]` of a platform module on one device. Its capacity is the device's number `limit` times `per`; a table of capacity 0 is not in the image.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ImageTable<'a> {
    name: &'a str,
    device: &'a str,
    limit: &'a str,
    per: u64,
}

impl<'a> ImageTable<'a> {
    pub const fn new(name: &'a str, device: &'a str, limit: &'a str, per: u64) -> ImageTable<'a> {
        ImageTable {
            name,
            device,
            limit,
            per,
        }
    }

    /// The table's name, as `limit = "device:NAME"` of a resource names it.
    pub fn name(&self) -> &'a str {
        self.name
    }

    /// The device (`dt2`).
    pub fn device(&self) -> &'a str {
        self.device
    }

    /// The device's number that sizes the table.
    pub fn limit(&self) -> &'a str {
        self.limit
    }

    /// Rows for each unit of [`Self::limit`].
    pub fn per(&self) -> u64 {
        self.per
    }
}
