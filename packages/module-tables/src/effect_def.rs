//! [`EffectDef`]: one `dk_effect_def`.

use crate::row::{Field, Kind};
use crate::{identity, Identity, Memory};
use dkrt_sdk::declaration as layout;

const fn number(at: u32) -> Field {
    Field::new(at, Kind::Number)
}

pub(crate) const FIELDS: [Field; 7] = {
    let [id, label, short_label] = identity::FIELDS;
    [
        id,
        label,
        short_label,
        number(layout::EFFECT_DEF_ROUTES),
        number(layout::EFFECT_DEF_ROUTE_DEF),
        number(layout::EFFECT_DEF_MIX_DEF),
        number(layout::EFFECT_DEF_FLAGS),
    ]
};

pub struct EffectDef<'m, M: Memory>(pub(crate) Identity<'m, M>);

impl<'m, M: Memory> EffectDef<'m, M> {
    pub fn identity(&self) -> &Identity<'m, M> {
        &self.0
    }

    /// The routes the effect may run on (`DK_ROUTE_*`); 0 is the master only.
    pub fn routes(&self) -> u32 {
        self.0 .0.number(layout::EFFECT_DEF_ROUTES)
    }

    pub fn route_def(&self) -> u32 {
        self.0 .0.number(layout::EFFECT_DEF_ROUTE_DEF)
    }

    pub fn mix_def(&self) -> u32 {
        self.0 .0.number(layout::EFFECT_DEF_MIX_DEF)
    }

    pub fn flags(&self) -> u32 {
        self.0 .0.number(layout::EFFECT_DEF_FLAGS)
    }
}
