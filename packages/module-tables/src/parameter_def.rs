//! [`ParameterDef`]: one `dk_parameter_def`, a knob of a machine or an effect, or a setting of the module.

use crate::identity::text;
use crate::{Entry, Fault, Memory};
use dkrt_sdk::declaration as layout;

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
        let number = |field| entry.plain(memory, field).map_err(|fault| (field, fault));
        let pointer = |field| entry.pointer(memory, field).map_err(|fault| (field, fault));
        // a null pointer is no text, unlike a pointer to an empty one
        let optional = |field| match pointer(field)? {
            None => Ok(None),
            Some(_) => text(memory, entry, field).map(Some),
        };
        let feel = number(layout::PARAMETER_DEF_FEEL)?;
        let flags = number(layout::PARAMETER_DEF_FLAGS)?;
        Ok(ParameterDef {
            id: text(memory, entry, layout::PARAMETER_DEF_ID)?,
            unit: optional(layout::PARAMETER_DEF_UNIT)?,
            label: text(memory, entry, layout::PARAMETER_DEF_LABEL)?,
            short_label: text(memory, entry, layout::PARAMETER_DEF_SHORT_LABEL)?,
            glyph: pointer(layout::PARAMETER_DEF_GLYPH)?,
            min: number(layout::PARAMETER_DEF_MIN)? as i32,
            max: number(layout::PARAMETER_DEF_MAX)? as i32,
            def: number(layout::PARAMETER_DEF_DEF)? as i32,
            feel: (feel >> 16) as u16,
            role: (feel >> 8) as u8,
            display: feel as u8,
            flags: (flags >> 16) as u16,
            scope: (flags >> 8) as u8,
            dsp: [
                number(layout::PARAMETER_DEF_DSP_MIN)?,
                number(layout::PARAMETER_DEF_DSP_MAX)?,
                number(layout::PARAMETER_DEF_DSP_DEF)?,
            ],
            above: optional(layout::PARAMETER_DEF_ABOVE)?,
            min_gap: number(layout::PARAMETER_DEF_MIN_GAP)?,
            on_click: entry
                .code(memory, layout::PARAMETER_DEF_ON_CLICK)
                .map_err(|fault| (layout::PARAMETER_DEF_ON_CLICK, fault))?,
            arg: pointer(layout::PARAMETER_DEF_ARG)?,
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
