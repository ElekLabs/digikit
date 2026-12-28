//! [`Identity`]: the three texts a machine and an effect start with.

use crate::row::{Field, Kind, Row};
use crate::Memory;
use dkrt_sdk::declaration as layout;

pub(crate) const FIELDS: [Field; 3] = [
    Field::new(layout::IDENTITY_DEF_ID, Kind::Text),
    Field::new(layout::IDENTITY_DEF_LABEL, Kind::Text),
    Field::new(layout::IDENTITY_DEF_SHORT_LABEL, Kind::Text),
];

/// A null pointer gives the empty text.
pub struct Identity<'m, M: Memory>(pub(crate) Row<'m, M>);

impl<'m, M: Memory> Identity<'m, M> {
    pub fn id(&self) -> &'m [u8] {
        self.0.text(layout::IDENTITY_DEF_ID)
    }

    pub fn label(&self) -> &'m [u8] {
        self.0.text(layout::IDENTITY_DEF_LABEL)
    }

    pub fn short_label(&self) -> &'m [u8] {
        self.0.text(layout::IDENTITY_DEF_SHORT_LABEL)
    }
}
