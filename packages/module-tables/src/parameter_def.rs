//! [`ParameterDef`]: one `dk_parameter_def`, a knob of a machine or an effect, or a setting of the module.

use crate::row::{Field, Kind, Row};
use crate::Memory;
use dkrt_sdk::declaration as layout;

const fn number(at: u32) -> Field {
    Field::new(at, Kind::Number)
}

const fn text(at: u32) -> Field {
    Field::new(at, Kind::Text)
}

pub(crate) const FIELDS: [Field; 20] = [
    text(layout::PARAMETER_DEF_ID),
    text(layout::PARAMETER_DEF_UNIT),
    text(layout::PARAMETER_DEF_LABEL),
    text(layout::PARAMETER_DEF_SHORT_LABEL),
    Field::new(layout::PARAMETER_DEF_GLYPH, Kind::Pointer),
    number(layout::PARAMETER_DEF_MIN),
    number(layout::PARAMETER_DEF_MAX),
    number(layout::PARAMETER_DEF_DEF),
    number(layout::PARAMETER_DEF_FEEL),
    number(layout::PARAMETER_DEF_FLAGS),
    number(layout::PARAMETER_DEF_DSP_MIN),
    number(layout::PARAMETER_DEF_DSP_MAX),
    number(layout::PARAMETER_DEF_DSP_DEF),
    text(layout::PARAMETER_DEF_ABOVE),
    number(layout::PARAMETER_DEF_MIN_GAP),
    Field::new(layout::PARAMETER_DEF_ON_CLICK, Kind::Code),
    Field::new(layout::PARAMETER_DEF_ARG, Kind::Value),
    text(layout::PARAMETER_DEF_DEPENDS),
    number(layout::PARAMETER_DEF_OFFERED),
    number(layout::PARAMETER_DEF_RETIRED),
];

pub struct ParameterDef<'m, M: Memory>(pub(crate) Row<'m, M>);

impl<'m, M: Memory> ParameterDef<'m, M> {
    pub fn id(&self) -> &'m [u8] {
        self.0.text(layout::PARAMETER_DEF_ID)
    }

    /// The id of the machine or effect; `None` for a setting of the module. A null pointer is no text, unlike a pointer to an empty one.
    pub fn unit(&self) -> Option<&'m [u8]> {
        self.0.optional_text(layout::PARAMETER_DEF_UNIT)
    }

    pub fn label(&self) -> &'m [u8] {
        self.0.text(layout::PARAMETER_DEF_LABEL)
    }

    pub fn short_label(&self) -> &'m [u8] {
        self.0.text(layout::PARAMETER_DEF_SHORT_LABEL)
    }

    /// The address of the glyph in the module.
    pub fn glyph(&self) -> Option<u32> {
        self.0.pointer(layout::PARAMETER_DEF_GLYPH)
    }

    pub fn min(&self) -> i32 {
        self.0.number(layout::PARAMETER_DEF_MIN) as i32
    }

    pub fn max(&self) -> i32 {
        self.0.number(layout::PARAMETER_DEF_MAX) as i32
    }

    pub fn def(&self) -> i32 {
        self.0.number(layout::PARAMETER_DEF_DEF) as i32
    }

    pub fn feel(&self) -> u16 {
        (self.0.number(layout::PARAMETER_DEF_FEEL) >> 16) as u16
    }

    pub fn role(&self) -> u8 {
        (self.0.number(layout::PARAMETER_DEF_FEEL) >> 8) as u8
    }

    pub fn display(&self) -> u8 {
        self.0.number(layout::PARAMETER_DEF_FEEL) as u8
    }

    pub fn flags(&self) -> u16 {
        (self.0.number(layout::PARAMETER_DEF_FLAGS) >> 16) as u16
    }

    pub fn scope(&self) -> u8 {
        (self.0.number(layout::PARAMETER_DEF_FLAGS) >> 8) as u8
    }

    /// The byte after `scope`: 0.
    pub(crate) fn reserved(&self) -> u8 {
        self.0.number(layout::PARAMETER_DEF_FLAGS) as u8
    }

    /// `dsp_min`, `dsp_max` and `dsp_def` of an effect, as the bits of an `f32`.
    pub fn dsp(&self) -> [u32; 3] {
        [
            layout::PARAMETER_DEF_DSP_MIN,
            layout::PARAMETER_DEF_DSP_MAX,
            layout::PARAMETER_DEF_DSP_DEF,
        ]
        .map(|field| self.0.number(field))
    }

    /// The id of the parameter this one stays above.
    pub fn above(&self) -> Option<&'m [u8]> {
        self.0.optional_text(layout::PARAMETER_DEF_ABOVE)
    }

    pub fn min_gap(&self) -> u32 {
        self.0.number(layout::PARAMETER_DEF_MIN_GAP)
    }

    pub fn on_click(&self) -> Option<u32> {
        self.0.pointer(layout::PARAMETER_DEF_ON_CLICK)
    }

    pub fn arg(&self) -> Option<u32> {
        self.0.pointer(layout::PARAMETER_DEF_ARG)
    }

    /// The id of the list parameter this one depends on.
    pub fn depends(&self) -> Option<&'m [u8]> {
        self.0.optional_text(layout::PARAMETER_DEF_DEPENDS)
    }

    /// The offered options of a list parameter (`DK_OFFERED`), and its retired ones (`DK_RETIRED`); 0: none.
    pub fn options(&self) -> [u32; 2] {
        [
            self.0.number(layout::PARAMETER_DEF_OFFERED),
            self.0.number(layout::PARAMETER_DEF_RETIRED),
        ]
    }

    /// Whether `arg` is set, the word of a setting.
    pub fn has_word(&self) -> bool {
        self.arg().is_some()
    }
}
