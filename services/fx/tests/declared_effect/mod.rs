//! One effect written both ways, for the tests that compare them: `Effect` is the data, `by_calls` makes the builder calls of a module's `init` for it, and `by_entry` gives the
//! collection the decoded entries of its declaration. The two share the data and nothing else.
#![allow(dead_code)]
use crate::fixture::{build, keys_a, module};
use dkrt_abi::declared::{unit_kind, DeclaredEffect, DeclaredParameter};
use dkrt_sdk::declaration as layout;
use dkrt_test_support::contract::{Init, Module};
use dkrt_test_support::DeclaredFake;

/// A glyph address of its own for each knob.
const GLYPHS: u32 = 0x4008;

pub struct Knob {
    pub id: &'static str,
    pub label: &'static str,
    pub short: &'static str,
    pub display: u32,
    pub range: [f32; 3],
    pub glyph: bool,
}

pub struct Effect {
    pub id: &'static str,
    pub label: &'static str,
    pub short: &'static str,
    /// 0: no route declared (no `dk_fx_set_routes`)
    pub routes: u32,
    pub route_def: u32,
    pub mix: Option<u32>,
    pub knobs: &'static [Knob],
}

const fn knob(
    id: &'static str,
    label: &'static str,
    short: &'static str,
    display: u32,
    range: [f32; 3],
) -> Knob {
    Knob {
        id,
        label,
        short,
        display,
        range,
        glyph: true,
    }
}

/// The send effect Ascend as its module declared it by calls, and its declaration (docs/findings/226-parameter-declaration-probe.md).
pub static ASCEND: Effect = Effect {
    id: "ascend",
    label: "Ascend",
    short: "ASC",
    routes: layout::ROUTE_SEND,
    route_def: layout::ROUTE_SEND,
    mix: None,
    knobs: &[
        knob(
            "rate",
            "Sweep Rate",
            "RATE",
            layout::PERCENT,
            [0.04, 0.30, 0.10],
        ),
        knob(
            "dir",
            "Sweep Direction",
            "DIR",
            layout::BIPOLAR,
            [-64.0, 63.0, 63.0],
        ),
        knob(
            "dens",
            "Notch Density",
            "DENS",
            layout::PERCENT,
            [0.0, 1.0, 0.5],
        ),
        knob(
            "depth",
            "Notch Depth",
            "DEPTH",
            layout::PERCENT,
            [0.0, 1.0, 0.45],
        ),
    ],
};

/// Everything an effect can declare: both routes with the send as default, a MIX default, seven knobs (the most) with both displays, decimal ranges, knobs with and without a
/// glyph.
pub static ALL: Effect = Effect {
    id: "all",
    label: "Twenty-three characters",
    short: "ALL",
    routes: layout::ROUTE_MASTER | layout::ROUTE_SEND,
    route_def: layout::ROUTE_SEND,
    mix: Some(32),
    knobs: &[
        knob(
            "k0",
            "Twenty-three characters",
            "SIXSIX",
            layout::PERCENT,
            [0.0, 1.27, 0.5],
        ),
        knob("k1", "Shift", "SHIFT", layout::BIPOLAR, [-64.0, 63.0, 0.0]),
        Knob {
            glyph: false,
            ..knob(
                "k2",
                "Fine",
                "FINE",
                layout::PERCENT,
                [-0.001, 0.001, 0.000_25],
            )
        },
        knob(
            "k3",
            "Fixed",
            "FIX",
            layout::PERCENT,
            [20.0, 20_000.0, 440.0],
        ),
        knob("k4", "Four", "FOUR", layout::PERCENT, [0.0, 1.0, 0.0]),
        knob("k5", "Five", "FIVE", layout::PERCENT, [0.0, 1.0, 1.0]),
        knob("k6", "Six", "SIX", layout::BIPOLAR, [-1.0, 1.0, -0.5]),
    ],
};

/// The frequency shifter as its module (`digikit/freqshift`) declared it by calls, and its declaration.
pub static FSHIFT: Effect = Effect {
    id: "fshift",
    label: "Freq Shifter",
    short: "FSH",
    routes: layout::ROUTE_SEND | layout::ROUTE_MASTER,
    route_def: layout::ROUTE_SEND,
    mix: None,
    knobs: &[
        knob(
            "shift",
            "Freq Shift",
            "SHIFT",
            layout::BIPOLAR,
            [-64.0, 63.0, 0.0],
        ),
        knob(
            "spread",
            "Stereo Spread",
            "SPREAD",
            layout::PERCENT,
            [0.0, 8.0, 0.0],
        ),
        Knob {
            glyph: false,
            ..knob(
                "drift",
                "Drift Depth",
                "DRIFT",
                layout::PERCENT,
                [0.0, 4.0, 0.0],
            )
        },
        knob(
            "rate",
            "Drift Rate",
            "RATE",
            layout::PERCENT,
            [0.03125, 0.125, 0.0625],
        ),
        knob(
            "feedback",
            "Feedback",
            "FDBK",
            layout::PERCENT,
            [0.0, 0.8, 0.0],
        ),
    ],
};

fn glyph_at(k: usize) -> u32 {
    GLYPHS + 2 * k as u32
}

fn c(text: &str) -> std::ffi::CString {
    std::ffi::CString::new(text).unwrap()
}

/// The builder calls of `effect`, as its `module.c` would make them.
pub fn by_calls(i: &mut Init, effect: &Effect) {
    let (name, short) = (c(effect.label), c(effect.short));
    unsafe {
        let fx = build::add_fx(
            i.core,
            i.ctx(),
            0,
            name.as_ptr().cast(),
            short.as_ptr().cast(),
        );
        if effect.routes != 0 {
            build::fx_routes(i.core, fx, effect.routes, effect.route_def);
        }
        if let Some(mix) = effect.mix {
            build::fx_mix(i.core, fx, mix);
        }
        let page = build::fx_add_page(i.core, fx, name.as_ptr().cast(), short.as_ptr().cast());
        for (k, knob) in effect.knobs.iter().enumerate() {
            let (name, short) = (c(knob.label), c(knob.short));
            let [min, max, def] = knob.range;
            let param = build::page_add_fx_param(
                i.core,
                page,
                name.as_ptr().cast(),
                short.as_ptr().cast(),
                knob.display,
                min,
                max,
                def,
            );
            if knob.glyph {
                build::param_glyph(i.core, param, glyph_at(k));
            }
        }
    }
}

/// `text` NUL padded.
fn field<const N: usize>(text: &str) -> [u8; N] {
    let mut out = [0; N];
    out[..text.len()].copy_from_slice(text.as_bytes());
    out
}

/// The entries the core gives for `effect`, of a module that declares it in its tables.
pub fn entries(effect: &Effect) -> DeclaredFake {
    DeclaredFake {
        effects: vec![DeclaredEffect {
            routes: effect.routes,
            route_def: effect.route_def,
            mix_def: effect.mix.unwrap_or(0),
            flags: if effect.mix.is_some() {
                layout::EFFECT_FLAG_MIX_SET
            } else {
                0
            },
            label: field(effect.label),
            short_label: field(effect.short),
            ..DeclaredEffect::EMPTY
        }],
        parameters: effect
            .knobs
            .iter()
            .enumerate()
            .map(|(k, knob)| DeclaredParameter {
                unit_kind: unit_kind::EFFECT,
                unit: 0,
                display: knob.display as u8,
                dsp: knob.range.map(f32::to_bits),
                glyph: if knob.glyph { glyph_at(k) } else { 0 },
                label: field(knob.label),
                short_label: field(knob.short),
                ..DeclaredParameter::EMPTY
            })
            .collect(),
        ..DeclaredFake::default()
    }
}

/// The module that declares `effect` in tables and makes no builder call: the core holds its entries, which the commit reads.
pub fn by_entry(i: &mut Init, effect: &Effect) {
    let owner = i.rec as u8 + 1;
    i.core.declared.borrow_mut().insert(owner, entries(effect));
}

pub fn ascend_calls(i: &mut Init) {
    by_calls(i, &ASCEND);
}
pub fn ascend_entries(i: &mut Init) {
    by_entry(i, &ASCEND);
}
pub fn fshift_calls(i: &mut Init) {
    by_calls(i, &FSHIFT);
}
pub fn fshift_entries(i: &mut Init) {
    by_entry(i, &FSHIFT);
}
pub fn all_calls(i: &mut Init) {
    by_calls(i, &ALL);
}
pub fn all_entries(i: &mut Init) {
    by_entry(i, &ALL);
}

/// The module of `init` under the keys of the first example effect: the same module name and effect id whichever way it is written.
pub fn effect_module(init: fn(&mut Init)) -> Module {
    module(0, keys_a, init, 1)
}
