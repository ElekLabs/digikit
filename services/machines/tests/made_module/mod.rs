//! A made-up module for the declaration tests: the bytes of its tables behind `module_tables::Memory`, laid out by the offsets of the SDK. Code and glyphs are addresses with
//! no bytes behind them, as far as a declaration goes.
#![allow(dead_code)]
use dkrt_sdk::declaration as layout;
use dkrt_test_support::DeclaredFake;
use module_tables::{Declaration, Fault, Memory, Table};

/// Where the module is loaded.
pub const BASE: u32 = 0x0100_0000;
/// The bytes of the image; the data lies at its start.
const IMAGE: u32 = 0x1_0000;

/// The address of a function or a glyph of the module, `n` in the second half of the image.
pub const fn at(n: u32) -> u32 {
    BASE + IMAGE / 2 + 4 * n
}

#[derive(Clone, Copy)]
pub struct Machine {
    pub id: &'static str,
    pub label: &'static str,
    pub short: &'static str,
}

#[derive(Clone, Copy)]
pub struct Parameter {
    pub id: &'static str,
    pub unit: &'static str,
    pub label: &'static str,
    pub short: &'static str,
    pub glyph: u32,
    pub min: i32,
    pub max: i32,
    pub def: i32,
    pub feel: u32,
    pub role: u32,
    pub flags: u32,
    pub above: Option<&'static str>,
    pub min_gap: u32,
    pub on_click: u32,
    pub arg: u32,
}

/// A parameter of `unit` with the knob range 0 to 127 units and nothing else.
pub const fn knob(
    unit: &'static str,
    id: &'static str,
    label: &'static str,
    short: &'static str,
    def: i32,
) -> Parameter {
    Parameter {
        id,
        unit,
        label,
        short,
        glyph: 0,
        min: 0,
        max: 127 << 8,
        def: def << 8,
        feel: 0,
        role: 0,
        flags: 0,
        above: None,
        min_gap: 0,
        on_click: 0,
        arg: 0,
    }
}

#[derive(Clone, Copy)]
pub struct Page {
    pub unit: &'static str,
    pub label: &'static str,
    pub short: &'static str,
    pub flags: u32,
    pub draw: u32,
    pub input: u32,
    pub arg: u32,
    /// (`DK_BIND_*`, index) by encoder
    pub binds: [(u8, u8); 8],
}

pub struct MadeModule {
    bytes: Vec<u8>,
    tables: [(u32, u32); 4],
}

impl MadeModule {
    pub fn new(machines: &[Machine], parameters: &[Parameter], pages: &[Page]) -> MadeModule {
        let mut m = MadeModule {
            // address 0 of the image holds nothing, so that no text is at the base
            bytes: vec![0; 4],
            tables: [(0, 0); 4],
        };
        let entries: Vec<Vec<(u32, u32)>> = machines
            .iter()
            .map(|u| {
                vec![
                    (layout::IDENTITY_DEF_ID, m.put_string(u.id)),
                    (layout::IDENTITY_DEF_LABEL, m.put_string(u.label)),
                    (layout::IDENTITY_DEF_SHORT_LABEL, m.put_string(u.short)),
                ]
            })
            .collect();
        m.tables[0] = m.table(layout::MACHINE_DEF_BYTES, &entries);
        let entries: Vec<Vec<(u32, u32)>> = parameters
            .iter()
            .map(|p| {
                vec![
                    (layout::PARAMETER_DEF_ID, m.put_string(p.id)),
                    (layout::PARAMETER_DEF_UNIT, m.put_string(p.unit)),
                    (layout::PARAMETER_DEF_LABEL, m.put_string(p.label)),
                    (layout::PARAMETER_DEF_SHORT_LABEL, m.put_string(p.short)),
                    (layout::PARAMETER_DEF_GLYPH, p.glyph),
                    (layout::PARAMETER_DEF_MIN, p.min as u32),
                    (layout::PARAMETER_DEF_MAX, p.max as u32),
                    (layout::PARAMETER_DEF_DEF, p.def as u32),
                    (layout::PARAMETER_DEF_FEEL, p.feel << 16 | p.role << 8),
                    (layout::PARAMETER_DEF_FLAGS, p.flags << 16),
                    (
                        layout::PARAMETER_DEF_ABOVE,
                        p.above.map_or(0, |id| m.put_string(id)),
                    ),
                    (layout::PARAMETER_DEF_MIN_GAP, p.min_gap),
                    (layout::PARAMETER_DEF_ON_CLICK, p.on_click),
                    (layout::PARAMETER_DEF_ARG, p.arg),
                ]
            })
            .collect();
        m.tables[2] = m.table(layout::PARAMETER_DEF_BYTES, &entries);
        let entries: Vec<Vec<(u32, u32)>> = pages
            .iter()
            .map(|g| {
                let mut words = vec![
                    (layout::PAGE_DEF_UNIT, m.put_string(g.unit)),
                    (layout::PAGE_DEF_LABEL, m.put_string(g.label)),
                    (layout::PAGE_DEF_SHORT_LABEL, m.put_string(g.short)),
                    (layout::PAGE_DEF_FLAGS, g.flags),
                    (layout::PAGE_DEF_DRAW, g.draw),
                    (layout::PAGE_DEF_INPUT, g.input),
                    (layout::PAGE_DEF_ARG, g.arg),
                ];
                for (i, (kind, index)) in g.binds.iter().enumerate() {
                    words.push((
                        layout::PAGE_DEF_BINDS + 4 * i as u32,
                        u32::from_be_bytes([*kind, *index, 0, 0]),
                    ));
                }
                words
            })
            .collect();
        m.tables[3] = m.table(layout::PAGE_DEF_BYTES, &entries);
        m
    }

    fn put_string(&mut self, text: &str) -> u32 {
        let at = BASE + self.bytes.len() as u32;
        self.bytes.extend_from_slice(text.as_bytes());
        self.bytes.push(0);
        at
    }

    /// The entries one after the other and their count word behind them: (the first entry, the count word).
    fn table(&mut self, stride: u32, entries: &[Vec<(u32, u32)>]) -> (u32, u32) {
        while self.bytes.len() % 4 != 0 {
            self.bytes.push(0);
        }
        let first = self.bytes.len();
        for words in entries {
            let start = self.bytes.len();
            self.bytes.resize(start + stride as usize, 0);
            self.bytes[start..start + 4].copy_from_slice(&stride.to_be_bytes());
            for &(field, value) in words {
                let at = start + field as usize;
                self.bytes[at..at + 4].copy_from_slice(&value.to_be_bytes());
            }
        }
        let count = self.bytes.len();
        self.bytes
            .extend_from_slice(&(entries.len() as u32).to_be_bytes());
        (BASE + first as u32, BASE + count as u32)
    }

    /// The module as the loader placed it at [`BASE`]: the whole image, and the `EXPORTS` items of its tables (name hash, image offset).
    pub fn placed(&self) -> (Vec<u8>, Vec<u8>) {
        let mut image = self.bytes.clone();
        image.resize(IMAGE as usize, 0);
        let names = [
            ("dk_module_machines", "dk_module_machines_count"),
            ("dk_module_effects", "dk_module_effects_count"),
            ("dk_module_parameters", "dk_module_parameters_count"),
            ("dk_module_pages", "dk_module_pages_count"),
        ];
        let mut exports = Vec::new();
        for ((first, count), (table, table_count)) in self.tables.iter().zip(names) {
            if *first == 0 {
                continue;
            }
            for (name, at) in [(table, first), (table_count, count)] {
                exports.extend_from_slice(&dkheader::name_hash(name).to_be_bytes());
                exports.extend_from_slice(&(at - BASE).to_be_bytes());
            }
        }
        (image, exports)
    }

    /// The entries the system package gives for this module; it passes the check of the packer.
    pub fn entries(&self) -> DeclaredFake {
        let table = |k: usize| {
            let (first, count) = self.tables[k];
            if first == 0 {
                return Table::NONE;
            }
            Table::read(self, first, count, 64, |_, _| Ok::<(), ()>(())).expect("a whole table")
        };
        let declaration = Declaration::new(self, table(0), table(1), table(2), table(3));
        module_tables::check(&declaration).expect("the made-up declaration passes the check");
        let (mut image, exports) = self.placed();
        DeclaredFake::decode(BASE, &mut image, &exports).expect("decodes")
    }
}

impl Memory for MadeModule {
    fn contains(&self, at: u32, len: u32) -> bool {
        at >= BASE && at.checked_add(len).is_some_and(|end| end <= BASE + IMAGE)
    }

    fn word(&self, at: u32) -> Result<u32, Fault> {
        let o = at.checked_sub(BASE).ok_or(Fault::Outside)? as usize;
        let b = self.bytes.get(o..o + 4).ok_or(Fault::Outside)?;
        Ok(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn pointer(&self, at: u32) -> Result<Option<u32>, Fault> {
        let word = self.word(at)?;
        Ok((word != 0).then_some(word))
    }

    fn text(&self, at: u32, max: usize) -> Result<&[u8], Fault> {
        let o = at.checked_sub(BASE).ok_or(Fault::Outside)? as usize;
        let rest = self.bytes.get(o..).ok_or(Fault::Outside)?;
        let n = rest.iter().position(|&b| b == 0).ok_or(Fault::NoEnd)?;
        rest.get(..n).filter(|_| n <= max).ok_or(Fault::NoEnd)
    }

    fn is_code(&self, at: u32) -> bool {
        at & 1 == 0 && self.contains(at, 1)
    }
}
