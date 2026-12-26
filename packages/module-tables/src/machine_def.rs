//! [`MachineDef`]: one `dk_machine_def`.

use crate::{Entry, Fault, Identity, Memory};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct MachineDef<'m> {
    identity: Identity<'m>,
}

impl<'m> MachineDef<'m> {
    pub(crate) fn read<M: Memory>(memory: &'m M, entry: &Entry) -> Result<Self, (u32, Fault)> {
        Ok(MachineDef {
            identity: Identity::read(memory, entry)?,
        })
    }

    pub fn identity(&self) -> &Identity<'m> {
        &self.identity
    }
}
