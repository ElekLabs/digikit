//! A declaration laid out as a packed image: four count words, the tables, then the texts.

use crate::{check, Declaration, PackedImage, Problem, Table};
use dkrt_sdk::declaration as layout;

#[derive(Clone)]
pub(super) struct Param {
    pub unit: Option<&'static str>,
    pub id: &'static str,
    pub label: &'static str,
    pub min: i32,
    pub max: i32,
    pub def: i32,
    pub feel: u16,
    pub role: u8,
    pub display: u8,
    pub flags: u16,
    pub scope: u8,
    pub dsp: [f32; 3],
    pub above: Option<&'static str>,
    pub min_gap: u32,
    pub depends: Option<&'static str>,
    pub offered: u32,
    pub retired: u32,
    pub on_click: bool,
    pub odd_click: bool,
    pub odd_glyph: bool,
    pub reserved: u8,
    /// the `arg` word: a number of the author's own
    pub arg: u32,
}

pub(super) fn knob(unit: &'static str, id: &'static str) -> Param {
    Param {
        unit: Some(unit),
        id,
        label: "Knob",
        min: 0,
        max: 127 << 8,
        def: 64 << 8,
        feel: 0,
        role: 0,
        display: 0,
        flags: 0,
        scope: 0,
        dsp: [0.0; 3],
        above: None,
        min_gap: 0,
        depends: None,
        offered: 0,
        retired: 0,
        on_click: false,
        odd_click: false,
        odd_glyph: false,
        reserved: 0,
        arg: 0,
    }
}

pub(super) fn effect_knob(unit: &'static str, id: &'static str) -> Param {
    Param {
        min: 0,
        max: 0,
        def: 0,
        display: layout::PERCENT as u8,
        dsp: [0.0, 1.0, 0.5],
        ..knob(unit, id)
    }
}

#[derive(Clone)]
pub(super) struct Page {
    pub unit: &'static str,
    /// two binds: (kind, index, the reserved bytes)
    pub binds: [(u8, u8, u16); 2],
    pub flags: u32,
    pub draw: bool,
    pub input: bool,
    pub arg: u32,
}

pub(super) fn page(unit: &'static str, first: (u8, u8), second: (u8, u8)) -> Page {
    Page {
        unit,
        binds: [(first.0, first.1, 0), (second.0, second.1, 0)],
        flags: 0,
        draw: true,
        input: true,
        arg: 0,
    }
}

/// The texts of the knob page of `unit`.
pub(super) fn knob_page(unit: &'static str) -> Page {
    Page {
        draw: false,
        input: false,
        ..page(unit, (0, 0), (0, 0))
    }
}

type Identity = (&'static str, &'static str, &'static str);

pub(super) struct Declared {
    pub machines: Vec<Identity>,
    /// identity, routes, default route, mix default, flags
    pub effects: Vec<(Identity, u32, u32, u32, u32)>,
    pub parameters: Vec<Param>,
    pub pages: Vec<Page>,
    /// bytes each entry has past the layout; negative: a parameter entry is that much shorter, the other tables are not
    pub longer: i32,
}

struct Image {
    bytes: Vec<u8>,
    relocs: Vec<(u32, u32)>,
}

impl Image {
    fn word(&mut self, at: usize, value: u32) {
        self.bytes[at..at + 4].copy_from_slice(&value.to_be_bytes());
    }

    fn pointer(&mut self, at: usize, to: u32) {
        self.word(at, to);
        self.relocs.push((at as u32, 0));
    }

    fn text(&mut self, at: usize, text: &str) {
        let to = self.bytes.len() as u32;
        self.bytes.extend_from_slice(text.as_bytes());
        self.bytes.push(0);
        self.pointer(at, to);
    }

    /// `count` entries of `size` bytes, each with its size set: where they are.
    fn table(&mut self, count: usize, size: u32) -> usize {
        let first = self.bytes.len();
        self.bytes.resize(first + count * size as usize, 0);
        for i in 0..count {
            self.word(first + i * size as usize, size);
        }
        first
    }

    fn identity(&mut self, at: usize, (id, label, short): Identity) {
        self.text(at + layout::IDENTITY_DEF_ID as usize, id);
        self.text(at + layout::IDENTITY_DEF_LABEL as usize, label);
        self.text(at + layout::IDENTITY_DEF_SHORT_LABEL as usize, short);
    }
}

/// What `check` says of `declared`.
pub(super) fn problem(declared: &Declared) -> Option<Problem> {
    let counts = [
        declared.machines.len(),
        declared.effects.len(),
        declared.parameters.len(),
        declared.pages.len(),
    ];
    let more = declared.longer.max(0) as u32;
    let sizes = [
        layout::MACHINE_DEF_BYTES + more,
        layout::EFFECT_DEF_BYTES + more,
        layout::PARAMETER_DEF_BYTES.wrapping_add_signed(declared.longer),
        layout::PAGE_DEF_BYTES + more,
    ];
    let mut image = Image {
        bytes: vec![0; 16],
        relocs: vec![],
    };
    for (i, n) in counts.iter().enumerate() {
        image.word(4 * i, *n as u32);
    }
    let firsts: Vec<usize> = (0..4).map(|i| image.table(counts[i], sizes[i])).collect();
    // where a function and a glyph are
    let code = image.table(1, 4) as u32;
    let entry = |t: usize, i: usize| firsts[t] + i * sizes[t] as usize;
    for (i, m) in declared.machines.iter().enumerate() {
        image.identity(entry(0, i), *m);
    }
    for (i, (identity, routes, def, mix, flags)) in declared.effects.iter().enumerate() {
        let at = entry(1, i);
        image.identity(at, *identity);
        for (field, value) in [
            (layout::EFFECT_DEF_ROUTES, *routes),
            (layout::EFFECT_DEF_ROUTE_DEF, *def),
            (layout::EFFECT_DEF_MIX_DEF, *mix),
            (layout::EFFECT_DEF_FLAGS, *flags),
        ] {
            image.word(at + field as usize, value);
        }
    }
    for (i, p) in declared.parameters.iter().enumerate() {
        let at = entry(2, i);
        let field = |f: u32| at + f as usize;
        image.text(field(layout::PARAMETER_DEF_ID), p.id);
        if let Some(unit) = p.unit {
            image.text(field(layout::PARAMETER_DEF_UNIT), unit);
        }
        image.text(field(layout::PARAMETER_DEF_LABEL), p.label);
        image.text(field(layout::PARAMETER_DEF_SHORT_LABEL), "KNOB");
        image.word(field(layout::PARAMETER_DEF_MIN), p.min as u32);
        image.word(field(layout::PARAMETER_DEF_MAX), p.max as u32);
        image.word(field(layout::PARAMETER_DEF_DEF), p.def as u32);
        let feel = u32::from(p.feel) << 16 | u32::from(p.role) << 8 | u32::from(p.display);
        image.word(field(layout::PARAMETER_DEF_FEEL), feel);
        let flags = u32::from(p.flags) << 16 | u32::from(p.scope) << 8 | u32::from(p.reserved);
        image.word(field(layout::PARAMETER_DEF_FLAGS), flags);
        for (n, value) in p.dsp.iter().enumerate() {
            image.word(
                field(layout::PARAMETER_DEF_DSP_MIN + 4 * n as u32),
                value.to_bits(),
            );
        }
        if let Some(above) = p.above {
            image.text(field(layout::PARAMETER_DEF_ABOVE), above);
        }
        image.word(field(layout::PARAMETER_DEF_MIN_GAP), p.min_gap);
        if let Some(depends) = p.depends {
            image.text(field(layout::PARAMETER_DEF_DEPENDS), depends);
        }
        // (not written when unset: an entry of an older layout is too short for them)
        if p.offered != 0 {
            image.word(field(layout::PARAMETER_DEF_OFFERED), p.offered);
            image.word(field(layout::PARAMETER_DEF_RETIRED), p.retired);
        }
        image.word(field(layout::PARAMETER_DEF_ARG), p.arg);
        if p.on_click || p.odd_click {
            let to = code + u32::from(p.odd_click);
            image.pointer(field(layout::PARAMETER_DEF_ON_CLICK), to);
        }
        if p.odd_glyph {
            image.pointer(field(layout::PARAMETER_DEF_GLYPH), code + 1);
        }
    }
    for (i, p) in declared.pages.iter().enumerate() {
        let at = entry(3, i);
        image.text(at + layout::PAGE_DEF_UNIT as usize, p.unit);
        image.text(at + layout::PAGE_DEF_LABEL as usize, "Page");
        image.text(at + layout::PAGE_DEF_SHORT_LABEL as usize, "PAGE");
        image.word(at + layout::PAGE_DEF_FLAGS as usize, p.flags);
        if p.draw {
            image.pointer(at + layout::PAGE_DEF_DRAW as usize, code);
        }
        if p.input {
            image.pointer(at + layout::PAGE_DEF_INPUT as usize, code);
        }
        image.word(at + layout::PAGE_DEF_ARG as usize, p.arg);
        for (n, (kind, index, reserved)) in p.binds.iter().enumerate() {
            let word = u32::from(*kind) << 24 | u32::from(*index) << 16 | u32::from(*reserved);
            image.word(at + layout::PAGE_DEF_BINDS as usize + 4 * n, word);
        }
    }
    let memory = PackedImage::new(&image.bytes, &image.relocs);
    let table = |i: usize| {
        let judge = |_, _| Ok::<(), ()>(());
        Table::read(&memory, firsts[i] as u32, 4 * i as u32, 64, judge).unwrap()
    };
    check(&Declaration::new(
        &memory,
        table(0),
        table(1),
        table(2),
        table(3),
    ))
    .err()
}
