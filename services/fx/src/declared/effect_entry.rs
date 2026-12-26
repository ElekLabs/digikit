//! [`EffectEntry`] and [`KnobEntry`]: one declared effect and its knobs, decoded and checked, as plain data. The service reads no module memory for them: whoever read and checked
//! the module's tables (`module_tables::check`) gives them.

/// One effect. The texts are printable ASCII without a NUL, of the lengths the check allows.
#[derive(Clone, Copy, Debug)]
pub struct EffectEntry<'a> {
    /// 1 to 23 bytes: the title of the page.
    pub label: &'a [u8],
    /// 1 to 3 bytes: the tab.
    pub short_label: &'a [u8],
    /// `DK_ROUTE_*`; 0: no route declared, the master only.
    pub routes: u32,
    /// One of `routes`, or 0: the master.
    pub route_def: u32,
    /// The default of the MIX knob, 0 to 127; `None`: not set.
    pub mix_def: Option<u32>,
    /// At most 7, in the order of the effect's words.
    pub knobs: &'a [KnobEntry<'a>],
}

/// One knob of an effect.
#[derive(Clone, Copy, Debug)]
pub struct KnobEntry<'a> {
    /// 1 to 23 bytes.
    pub label: &'a [u8],
    /// 1 to 6 bytes: the name under the knob.
    pub short_label: &'a [u8],
    /// `DK_PERCENT` or `DK_BIPOLAR`.
    pub display: u32,
    /// `dsp_min`, `dsp_max` and `dsp_def`, as the bits of an `f32`.
    pub dsp: [u32; 3],
    /// The address of the knob's glyph in the module; 0: the stock knob.
    pub glyph: u32,
}
