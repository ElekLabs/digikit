//! [`ParameterDef`]: one `dk_parameter_def`, a knob of a machine or an effect, or a setting of the module.

use crate::identity::text;
use crate::{Entry, Fault, Memory};
use dkrt_sdk::declaration as layout;

const NUMBERS: [u32; 9] = [
    layout::PARAMETER_DEF_MIN,
    layout::PARAMETER_DEF_MAX,
    layout::PARAMETER_DEF_DEF,
    layout::PARAMETER_DEF_FEEL,
    layout::PARAMETER_DEF_FLAGS,
    layout::PARAMETER_DEF_DSP_MIN,
    layout::PARAMETER_DEF_DSP_MAX,
    layout::PARAMETER_DEF_DSP_DEF,
    layout::PARAMETER_DEF_MIN_GAP,
];
const TEXTS: [u32; 5] = [
    layout::PARAMETER_DEF_ID,
    layout::PARAMETER_DEF_LABEL,
    layout::PARAMETER_DEF_SHORT_LABEL,
    layout::PARAMETER_DEF_UNIT,
    layout::PARAMETER_DEF_ABOVE,
];
/// The pointers that are not code: the two texts that may be absent and the glyph.
const POINTERS: [u32; 3] = [
    layout::PARAMETER_DEF_UNIT,
    layout::PARAMETER_DEF_ABOVE,
    layout::PARAMETER_DEF_GLYPH,
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ParameterDef<'m> {
    pub(crate) id: &'m [u8],
    /// The id of the machine or effect; `None` for a setting of the module.
    pub(crate) unit: Option<&'m [u8]>,
    pub(crate) label: &'m [u8],
    pub(crate) short_label: &'m [u8],
    pub(crate) glyph: Option<u32>,
    pub(crate) min: i32,
    pub(crate) max: i32,
    pub(crate) def: i32,
    pub(crate) feel: u16,
    pub(crate) role: u8,
    pub(crate) display: u8,
    pub(crate) flags: u16,
    pub(crate) scope: u8,
    /// The byte after `scope`: 0.
    pub(crate) reserved: u8,
    /// The decimal range of an effect's DSP and its default, as the bits of an `f32`.
    pub(crate) dsp: [u32; 3],
    /// The id of the parameter this one stays above.
    pub(crate) above: Option<&'m [u8]>,
    pub(crate) min_gap: u32,
    pub(crate) on_click: Option<u32>,
    pub(crate) arg: Option<u32>,
}

impl<'m> ParameterDef<'m> {
    pub(crate) fn read<M: Memory>(memory: &'m M, entry: &Entry) -> Result<Self, (u32, Fault)> {
        // the numbers and the texts are read by loops: the device carries this reader, and a loop is one copy of each read
        let mut numbers = [0u32; NUMBERS.len()];
        for (to, field) in numbers.iter_mut().zip(NUMBERS) {
            *to = entry.plain(memory, field).map_err(|fault| (field, fault))?;
        }
        let [min, max, def, feel, flags, dsp_min, dsp_max, dsp_def, min_gap] = numbers;
        let mut texts: [&'m [u8]; TEXTS.len()] = [&[]; TEXTS.len()];
        for (to, field) in texts.iter_mut().zip(TEXTS) {
            *to = text(memory, entry, field)?;
        }
        let [id, label, short_label, unit, above] = texts;
        let mut pointers = [None; POINTERS.len()];
        for (to, field) in pointers.iter_mut().zip(POINTERS) {
            *to = entry
                .pointer(memory, field)
                .map_err(|fault| (field, fault))?;
        }
        let [unit_at, above_at, glyph] = pointers;
        Ok(ParameterDef {
            id,
            // a null pointer is no text, unlike a pointer to an empty one
            unit: unit_at.map(|_| unit),
            label,
            short_label,
            glyph,
            min: min as i32,
            max: max as i32,
            def: def as i32,
            feel: (feel >> 16) as u16,
            role: (feel >> 8) as u8,
            display: feel as u8,
            flags: (flags >> 16) as u16,
            scope: (flags >> 8) as u8,
            reserved: flags as u8,
            dsp: [dsp_min, dsp_max, dsp_def],
            above: above_at.map(|_| above),
            min_gap,
            on_click: entry
                .code(memory, layout::PARAMETER_DEF_ON_CLICK)
                .map_err(|fault| (layout::PARAMETER_DEF_ON_CLICK, fault))?,
            arg: entry
                .value(memory, layout::PARAMETER_DEF_ARG)
                .map_err(|fault| (layout::PARAMETER_DEF_ARG, fault))?,
        })
    }

    pub fn id(&self) -> &'m [u8] {
        self.id
    }

    pub fn unit(&self) -> Option<&'m [u8]> {
        self.unit
    }

    pub fn label(&self) -> &'m [u8] {
        self.label
    }

    pub fn short_label(&self) -> &'m [u8] {
        self.short_label
    }

    /// The address of the glyph in the module.
    pub fn glyph(&self) -> Option<u32> {
        self.glyph
    }

    pub fn min(&self) -> i32 {
        self.min
    }

    pub fn max(&self) -> i32 {
        self.max
    }

    pub fn def(&self) -> i32 {
        self.def
    }

    pub fn feel(&self) -> u16 {
        self.feel
    }

    pub fn role(&self) -> u8 {
        self.role
    }

    pub fn display(&self) -> u8 {
        self.display
    }

    pub fn flags(&self) -> u16 {
        self.flags
    }

    pub fn scope(&self) -> u8 {
        self.scope
    }

    /// `dsp_min`, `dsp_max` and `dsp_def` of an effect, as the bits of an `f32`.
    pub fn dsp(&self) -> [u32; 3] {
        self.dsp
    }

    pub fn above(&self) -> Option<&'m [u8]> {
        self.above
    }

    pub fn min_gap(&self) -> u32 {
        self.min_gap
    }

    pub fn on_click(&self) -> Option<u32> {
        self.on_click
    }

    pub fn arg(&self) -> Option<u32> {
        self.arg
    }
}
