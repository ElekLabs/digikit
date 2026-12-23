//! One module of a fixture and the DSP section it brings.
use super::*;

/// The DSP section a module brings: how many voice and effect rows its records claim (the fields of the entries follow `salt`), and whether it has a track-table record
/// (version 5; the module's local id).
#[derive(Clone, Copy, Default)]
pub struct Dsp {
    pub voices: u32,
    pub fxs: u32,
    pub bank: Option<u32>,
    /// A number that sets the fields of the module's voice and effect entries to other values (0: the fields stay 0). Two modules with the same keys and other
    /// salts claim the same rows with other contents, so a row word that a release leaves behind shows.
    pub salt: u32,
}

impl Dsp {
    pub fn any(&self) -> bool {
        self.voices + self.fxs > 0 || self.bank.is_some()
    }
}

/// One module of a fixture: its place in the selection, its header's keys, its `init` and its DSP rows (a voice for each machine key of the keys table, an effect
/// record for each `fxs`).
pub struct Module {
    /// The module's index in the boot's selection (`CoreApi::boot_index` while it loads; `settle` gets the keys of every module of the fixture in this order).
    pub sel: u32,
    pub keys: fn() -> KeysCopy,
    /// The keys of other record kinds of the service under test that the header table lists, (local kind, keys): what `CoreApi::keys_of` gives a service that numbers or checks them.
    pub groups: &'static [(u32, &'static [u32])],
    pub init: fn(&mut Init),
    pub dsp: Dsp,
}

impl Module {
    /// A module of a service that has no machine keys and no DSP rows: its place in the selection, the keys it lists in the header table for other record kinds (`groups`), and
    /// its `init`.
    pub const fn new(
        sel: u32,
        groups: &'static [(u32, &'static [u32])],
        init: fn(&mut Init),
    ) -> Module {
        Module {
            sel,
            keys: KeysCopy::empty,
            groups,
            init,
            dsp: Dsp {
                voices: 0,
                fxs: 0,
                bank: None,
                salt: 0,
            },
        }
    }
}
