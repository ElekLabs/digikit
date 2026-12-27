//! [`MachineDef`]: one `dk_machine_def`.

use crate::{identity, Identity, Memory};

pub(crate) use identity::FIELDS;

pub struct MachineDef<'m, M: Memory>(pub(crate) Identity<'m, M>);

impl<'m, M: Memory> MachineDef<'m, M> {
    pub fn identity(&self) -> &Identity<'m, M> {
        &self.0
    }
}
