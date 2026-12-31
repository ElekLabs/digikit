//! [`Mapping`]: one record, what it can hold and which records are the same mapping.
use super::MAX_CODE;
use crate::source;
use dkrt_abi::binding::TargetId;
use dkrt_abi::parameter::TrackLimits;

/// The kind of a source, the high nibble of `Mapping::source`: an empty slot, a control change, an NRPN, a note.
pub const EMPTY: u8 = 0;
pub const CC: u8 = 1;
pub const NRPN: u8 = 2;
pub const NOTE: u8 = 3;
/// The kind of a target, the high 3 bits of `Mapping::target`: a knob of the firmware, a knob of a module, an action of a module.
pub const STOCK: u8 = 1;
pub const MODULE: u8 = 2;
pub const ACTION: u8 = 3;

/// One mapping. The order of the fields is the saved order; `number` and `source` come first, for the walk of a message.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct Mapping {
    /// The number of the source: a control change or note number, 0 to 127, or an NRPN number (14 bits).
    pub number: u16,
    /// `kind << 4 | channel`.
    pub source: u8,
    /// `kind << 5 | track`.
    pub target: u8,
    /// The knob's value at CC value 0 and at 127; `from` may be above `to`.
    pub from: u8,
    pub to: u8,
    /// The firmware's code of a stock knob; 0 for a module's.
    pub code: u16,
    /// The knob or action of a module. For a stock knob the service keeps here the check of the row behind the code.
    pub param: TargetId,
}

const _: () = assert!(core::mem::size_of::<Mapping>() == 16);

impl Mapping {
    pub const NONE: Mapping = Mapping {
        number: 0,
        source: 0,
        target: 0,
        from: 0,
        to: 0,
        code: 0,
        param: TargetId::new(0, 0),
    };

    /// The record as its bytes, in four words: how it is compared and written.
    #[inline(always)]
    pub(super) fn words(&self) -> &[u32; 4] {
        // SAFETY: a record is 16 bytes aligned to 4, with no padding
        unsafe { &*(self as *const Mapping).cast() }
    }

    #[inline(always)]
    pub fn source_kind(&self) -> u8 {
        self.source >> 4
    }

    #[inline(always)]
    pub fn target_kind(&self) -> u8 {
        self.target >> 5
    }

    #[inline(always)]
    pub fn track(&self) -> u32 {
        u32::from(self.target & 0x1f)
    }

    #[inline(always)]
    pub fn is_empty(&self) -> bool {
        self.source_kind() == EMPTY
    }

    /// Whether this version can use the record: the one rule of a save and of a load. Another record in the store is damaged, or of a later version: it stays as it
    /// is, dead, until it is deleted.
    pub fn valid(&self, limits: &TrackLimits) -> bool {
        self.kinds_fit()
            && limits.writable(self.track())
            && source::number_fits(self.source_kind(), self.number)
            && (self.from | self.to) <= 127
            && u32::from(self.code) <= MAX_CODE
    }

    /// A control change or an NRPN sets a knob or runs an action; a note runs an action.
    #[inline(always)]
    pub fn kinds_fit(&self) -> bool {
        match self.source_kind() {
            CC | NRPN => matches!(self.target_kind(), STOCK | MODULE | ACTION),
            NOTE => self.target_kind() == ACTION,
            _ => false,
        }
    }

    /// The same source, track and knob: a save of the one takes the place of the other. A stock knob is its code; a module's (code 0) is its ids.
    pub fn same(&self, other: &Mapping) -> bool {
        // number, source and target are the first word
        self.words()[0] == other.words()[0]
            && self.code == other.code
            && (self.target_kind() == STOCK || self.param == other.param)
    }
}

impl PartialEq for Mapping {
    fn eq(&self, other: &Mapping) -> bool {
        self.words() == other.words()
    }
}

impl Eq for Mapping {}
