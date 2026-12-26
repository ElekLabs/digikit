//! One effect written both ways, for the tests that compare them: `Effect` is the data, `by_calls` makes the builder calls of a module's `init` for it, and `by_table` gives the
//! commit the module's declaration tables, laid out in an image as the packer leaves it. The two share the data and nothing else.
#![allow(dead_code)]
use crate::fixture::{build, keys_a, module};
use dkheader::name_hash;
use dkrt_sdk::declaration as layout;
use dkrt_test_support::contract::{Init, Module};

/// The image offset of the glyphs: two bytes each, so every glyph has an address of its own.
const GLYPHS_AT: u32 = 8;
const EFFECT_AT: u32 = 40;

pub struct Knob {
    pub id: &'static str,
    pub label: &'static str,
    pub short: &'static str,
    pub display: u32,
    pub range: [f32; 3],
    pub glyph: bool,
    pub flags: u16,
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
        flags: 0,
    }
}

/// `modules/fx/digikit/ascend/src/module.c`, and its declaration (docs/findings/226-parameter-declaration-probe.md).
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
/// glyph and one an LFO may not move.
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
        Knob {
            flags: layout::PARAMETER_FLAG_NO_LFO as u16,
            ..knob(
                "k3",
                "Fixed",
                "FIX",
                layout::PERCENT,
                [20.0, 20_000.0, 440.0],
            )
        },
        knob("k4", "Four", "FOUR", layout::PERCENT, [0.0, 1.0, 0.0]),
        knob("k5", "Five", "FIVE", layout::PERCENT, [0.0, 1.0, 1.0]),
        knob("k6", "Six", "SIX", layout::BIPOLAR, [-1.0, 1.0, -0.5]),
    ],
};

fn glyph_at(k: usize) -> u32 {
    Init::BASE + GLYPHS_AT + 2 * k as u32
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

/// The image of a module that declares `effect` and nothing else, and the `EXPORTS` items of its two tables.
pub fn tables(effect: &Effect) -> (Vec<u8>, Vec<u8>) {
    let params_at = EFFECT_AT + layout::EFFECT_DEF_BYTES;
    let texts_at = params_at + layout::PARAMETER_DEF_BYTES * effect.knobs.len() as u32;
    let mut image = vec![0u8; texts_at as usize];
    let word = |image: &mut Vec<u8>, at: u32, value: u32| {
        image[at as usize..][..4].copy_from_slice(&value.to_be_bytes());
    };
    let text = |image: &mut Vec<u8>, at: u32, value: &str| {
        let to = image.len() as u32;
        image.extend_from_slice(value.as_bytes());
        image.push(0);
        word(image, at, Init::BASE + to);
    };
    word(&mut image, 0, 1);
    word(&mut image, 4, effect.knobs.len() as u32);
    word(&mut image, EFFECT_AT, layout::EFFECT_DEF_BYTES);
    for (field, value) in [
        (layout::IDENTITY_DEF_ID, effect.id),
        (layout::IDENTITY_DEF_LABEL, effect.label),
        (layout::IDENTITY_DEF_SHORT_LABEL, effect.short),
    ] {
        text(&mut image, EFFECT_AT + field, value);
    }
    for (field, value) in [
        (layout::EFFECT_DEF_ROUTES, effect.routes),
        (layout::EFFECT_DEF_ROUTE_DEF, effect.route_def),
        (layout::EFFECT_DEF_MIX_DEF, effect.mix.unwrap_or(0)),
        (
            layout::EFFECT_DEF_FLAGS,
            effect.mix.map_or(0, |_| layout::EFFECT_FLAG_MIX_SET),
        ),
    ] {
        word(&mut image, EFFECT_AT + field, value);
    }
    for (k, knob) in effect.knobs.iter().enumerate() {
        let at = params_at + layout::PARAMETER_DEF_BYTES * k as u32;
        word(&mut image, at, layout::PARAMETER_DEF_BYTES);
        for (field, value) in [
            (layout::PARAMETER_DEF_ID, knob.id),
            (layout::PARAMETER_DEF_UNIT, effect.id),
            (layout::PARAMETER_DEF_LABEL, knob.label),
            (layout::PARAMETER_DEF_SHORT_LABEL, knob.short),
        ] {
            text(&mut image, at + field, value);
        }
        if knob.glyph {
            word(&mut image, at + layout::PARAMETER_DEF_GLYPH, glyph_at(k));
        }
        // feel (u16), role (u8) and display (u8) are one word; flags (u16), scope and a pad another
        word(&mut image, at + layout::PARAMETER_DEF_FEEL, knob.display);
        word(
            &mut image,
            at + layout::PARAMETER_DEF_FLAGS,
            u32::from(knob.flags) << 16,
        );
        for (n, value) in knob.range.iter().enumerate() {
            word(
                &mut image,
                at + layout::PARAMETER_DEF_DSP_MIN + 4 * n as u32,
                value.to_bits(),
            );
        }
    }
    let exports = [
        ("dk_module_effects", EFFECT_AT),
        ("dk_module_effects_count", 0),
        ("dk_module_parameters", params_at),
        ("dk_module_parameters_count", 4),
    ]
    .iter()
    .flat_map(|(name, at)| [name_hash(name).to_be_bytes(), at.to_be_bytes()].concat())
    .collect();
    (image, exports)
}

/// The module's commit reads `effect` from its tables: it has no `init`.
pub fn by_table(i: &mut Init, effect: &Effect) {
    let (image, exports) = tables(effect);
    i.declare(image, exports);
}

pub fn ascend_calls(i: &mut Init) {
    by_calls(i, &ASCEND);
}
pub fn ascend_table(i: &mut Init) {
    by_table(i, &ASCEND);
}
pub fn all_calls(i: &mut Init) {
    by_calls(i, &ALL);
}
pub fn all_table(i: &mut Init) {
    by_table(i, &ALL);
}

/// The module of `init` under the keys of the first example effect: the same module name and effect id whichever way it is written.
pub fn effect_module(init: fn(&mut Init)) -> Module {
    module(0, keys_a, init, 1)
}
