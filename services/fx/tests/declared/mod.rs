//! What a made-up module declares of its effects, as the core gives it to the service (`DeclaredFake`). The system package's reading of the tables is proven in
//! `packages/module-tables`; here the entries are written directly, so a test can hold any value.
#![allow(dead_code)]
use dkrt_abi::declared::{unit_kind, DeclaredEffect, DeclaredParameter};
use dkrt_sdk::declaration as layout;
use dkrt_test_support::DeclaredFake;

/// A text field of an entry: NUL padded.
fn text<const N: usize>(s: &str) -> [u8; N] {
    let mut out = [0; N];
    out[..s.len()].copy_from_slice(s.as_bytes());
    out
}

#[derive(Default)]
pub struct Module(pub DeclaredFake);

impl Module {
    pub fn new() -> Module {
        Module::default()
    }

    /// The next effect of the table, on the master only and with no MIX default: its place.
    pub fn effect(&mut self, label: &str, short: &str) -> u32 {
        self.0.effects.push(DeclaredEffect {
            label: text(label),
            short_label: text(short),
            ..DeclaredEffect::EMPTY
        });
        self.0.effects.len() as u32 - 1
    }

    /// The routes of effect `at` (`DK_ROUTE_*`) and the one it starts on.
    pub fn routes(&mut self, at: u32, allowed: u32, def: u32) {
        let e = &mut self.0.effects[at as usize];
        (e.routes, e.route_def) = (allowed, def);
    }

    /// The MIX default of effect `at`.
    pub fn mix(&mut self, at: u32, def: u32) {
        let e = &mut self.0.effects[at as usize];
        (e.mix_def, e.flags) = (def, e.flags | layout::EFFECT_FLAG_MIX_SET);
    }

    /// The next knob of effect `at`: `display` (`DK_PERCENT`, `DK_BIPOLAR`) and `[min, max, default]`. Its place in the parameter table.
    pub fn knob(
        &mut self,
        at: u32,
        label: &str,
        short: &str,
        display: u32,
        range: [f32; 3],
    ) -> u32 {
        self.0.parameters.push(DeclaredParameter {
            id: dkheader::name_hash(label),
            unit_kind: unit_kind::EFFECT,
            unit: at,
            display: display as u8,
            dsp: range.map(f32::to_bits),
            label: text(label),
            short_label: text(short),
            ..DeclaredParameter::EMPTY
        });
        self.0.parameters.len() as u32 - 1
    }

    /// The glyph of the knob at `parameter`.
    pub fn glyph(&mut self, parameter: u32, address: u32) {
        self.0.parameters[parameter as usize].glyph = address;
    }
}
