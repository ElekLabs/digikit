//! `LimitKind`: why a limit is what it is.

use serde::Deserialize;

/// Why a limit is what it is (docs/plans/extensibility.md section 6.3); the `limit_kind` byte of a `RESOURCES` item.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum LimitKind {
    /// A number saved in projects, kits or records.
    Format,
    /// DSP voices and time.
    Physical,
    /// Device memory.
    Budget,
    /// A firmware slot count that a shared table or a hook replaces.
    Slots,
}

impl LimitKind {
    /// The byte of the `RESOURCES` item.
    pub fn byte(self) -> u8 {
        match self {
            LimitKind::Format => dkheader::limit_kind::FORMAT,
            LimitKind::Physical => dkheader::limit_kind::PHYSICAL,
            LimitKind::Budget => dkheader::limit_kind::BUDGET,
            LimitKind::Slots => dkheader::limit_kind::SLOTS,
        }
    }
}
