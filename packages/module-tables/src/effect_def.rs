//! [`EffectDef`]: one `dk_effect_def`.

use crate::{Entry, Fault, Identity, Memory};
use dkrt_sdk::declaration as layout;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct EffectDef<'m> {
    identity: Identity<'m>,
    routes: u32,
    route_def: u32,
    mix_def: u32,
    flags: u32,
}

impl<'m> EffectDef<'m> {
    pub(crate) fn read<M: Memory>(memory: &'m M, entry: &Entry) -> Result<Self, (u32, Fault)> {
        let number = |field| entry.plain(memory, field).map_err(|fault| (field, fault));
        Ok(EffectDef {
            identity: Identity::read(memory, entry)?,
            routes: number(layout::EFFECT_DEF_ROUTES)?,
            route_def: number(layout::EFFECT_DEF_ROUTE_DEF)?,
            mix_def: number(layout::EFFECT_DEF_MIX_DEF)?,
            flags: number(layout::EFFECT_DEF_FLAGS)?,
        })
    }

    pub fn identity(&self) -> &Identity<'m> {
        &self.identity
    }

    /// The routes the effect may run on (`DK_ROUTE_*`); 0 is the master only.
    pub fn routes(&self) -> u32 {
        self.routes
    }

    pub(crate) fn route_def(&self) -> u32 {
        self.route_def
    }

    pub(crate) fn mix_def(&self) -> u32 {
        self.mix_def
    }

    pub(crate) fn flags(&self) -> u32 {
        self.flags
    }
}
