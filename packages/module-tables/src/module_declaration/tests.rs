//! Made-up modules: tables, strings and `EXPORTS` items laid out in bytes as a placed module holds them, by the offsets of the SDK.

use super::*;
use dkheader::name_hash;
use dkheader::name_hash_bytes;
use dkrt_abi::declared::{text, unit_kind, DeclaredBind, NONE};
use dkrt_sdk::declaration as layout;
use std::vec::Vec;

const BASE: u32 = 0x0100_0000;
const SIZE: u32 = 0x4000;
/// Addresses of a function and a glyph: the second half of the image.
const CODE: u32 = BASE + 0x3000;
const GLYPH: u32 = BASE + 0x3100;

/// A placed image: no relocation left.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Placed;

impl Relocations for Placed {
    const NONE: Placed = Placed;

    fn bases_at(&self, _offset: u32) -> u32 {
        0
    }
}

/// One entry: its words other than the size.
type Fields = Vec<(u32, u32)>;

struct Made {
    bytes: Box<[u8]>,
    /// The first free offset.
    next: u32,
    exports: Vec<u8>,
}

impl Made {
    fn new() -> Made {
        Made {
            bytes: std::vec![0; SIZE as usize].into_boxed_slice(),
            // offset 0 holds nothing, so that nothing is at the base
            next: 4,
            exports: Vec::new(),
        }
    }

    fn word(&mut self, at: u32, word: u32) {
        let o = (at - BASE) as usize;
        self.bytes[o..o + 4].copy_from_slice(&word.to_be_bytes());
    }

    fn take(&mut self, len: u32) -> u32 {
        let at = BASE + self.next;
        self.next += len.next_multiple_of(4);
        at
    }

    fn string(&mut self, s: &str) -> u32 {
        let at = self.take(s.len() as u32 + 1);
        let o = (at - BASE) as usize;
        self.bytes[o..o + s.len()].copy_from_slice(s.as_bytes());
        at
    }

    fn export(&mut self, name: &str, at: u32) {
        self.exports.extend(name_hash(name).to_be_bytes());
        self.exports.extend((at - BASE).to_be_bytes());
    }

    /// The table `name` of entries of `stride` bytes and its count word: the address of each entry.
    fn table(&mut self, name: &str, stride: u32, entries: &[Fields]) -> Vec<u32> {
        let first = self.take(stride * entries.len() as u32);
        let count = self.take(4);
        self.word(count, entries.len() as u32);
        self.export(name, first);
        self.export(&std::format!("{name}_count"), count);
        entries
            .iter()
            .enumerate()
            .map(|(i, fields)| {
                let at = first + stride * i as u32;
                self.word(at, stride);
                for &(field, word) in fields {
                    self.word(at + field, word);
                }
                at
            })
            .collect()
    }

    fn read(&mut self) -> Result<Option<ModuleDeclaration<Placed>>, Refusal> {
        let image = core::ptr::NonNull::new(self.bytes.as_mut_ptr()).unwrap();
        // SAFETY: the box holds `SIZE` bytes and outlives every view of the test that made it.
        let memory = unsafe { LoadedModule::placed(image, BASE, SIZE) };
        ModuleDeclaration::read(memory, &self.exports)
    }
}

/// The entries of each table of the made module, to change before it is laid out.
struct Tables {
    machines: Vec<Fields>,
    effects: Vec<Fields>,
    parameters: Vec<Fields>,
    pages: Vec<Fields>,
}

fn identity(m: &mut Made, id: &str, label: &str, short: &str) -> Fields {
    std::vec![
        (layout::IDENTITY_DEF_ID, m.string(id)),
        (layout::IDENTITY_DEF_LABEL, m.string(label)),
        (layout::IDENTITY_DEF_SHORT_LABEL, m.string(short)),
    ]
}

fn parameter(m: &mut Made, id: &str, unit: Option<&str>) -> Fields {
    let mut fields = std::vec![
        (layout::PARAMETER_DEF_ID, m.string(id)),
        (layout::PARAMETER_DEF_LABEL, m.string("Label")),
        (layout::PARAMETER_DEF_SHORT_LABEL, m.string("SHRT")),
        (layout::PARAMETER_DEF_MAX, 127 << 8),
    ];
    if let Some(unit) = unit {
        fields.push((layout::PARAMETER_DEF_UNIT, m.string(unit)));
    }
    fields
}

/// A machine, an effect, three parameters of the machine, one of the effect, a setting and a page.
fn full(m: &mut Made) -> Tables {
    let machine = identity(m, "pluck", "Pluck", "PLK");
    let mut effect = identity(m, "echo", "Echo", "ECH");
    effect.extend([
        (layout::EFFECT_DEF_ROUTES, 3),
        (layout::EFFECT_DEF_ROUTE_DEF, 2),
        (layout::EFFECT_DEF_MIX_DEF, 64),
        (layout::EFFECT_DEF_FLAGS, layout::EFFECT_FLAG_MIX_SET),
    ]);
    let mut decay = parameter(m, "decay", Some("pluck"));
    decay.extend([
        (layout::PARAMETER_DEF_GLYPH, GLYPH),
        (layout::PARAMETER_DEF_MIN, 1 << 8),
        (layout::PARAMETER_DEF_DEF, 64 << 8),
        (layout::PARAMETER_DEF_FEEL, 5 << 16 | 1 << 8),
        (
            layout::PARAMETER_DEF_FLAGS,
            layout::PARAMETER_FLAG_LATCHED << 16,
        ),
        (layout::PARAMETER_DEF_ON_CLICK, CODE),
        (layout::PARAMETER_DEF_ARG, 7),
    ]);
    let mut tone = parameter(m, "tone", Some("pluck"));
    tone.extend([
        (layout::PARAMETER_DEF_ABOVE, m.string("decay")),
        (layout::PARAMETER_DEF_MIN_GAP, 4),
    ]);
    let mut mix = parameter(m, "time", Some("echo"));
    mix.extend([
        (layout::PARAMETER_DEF_FEEL, 1),
        (layout::PARAMETER_DEF_DSP_MIN, 0f32.to_bits()),
        (layout::PARAMETER_DEF_DSP_MAX, 2f32.to_bits()),
        (layout::PARAMETER_DEF_DSP_DEF, 1f32.to_bits()),
    ]);
    let mut mode = parameter(m, "mode", None);
    mode.push((layout::PARAMETER_DEF_FLAGS, layout::SCOPE_KIT << 8));
    let binds = |kind: u32, index: u32| kind << 24 | index << 16;
    let page = std::vec![
        (layout::PAGE_DEF_UNIT, m.string("pluck")),
        (layout::PAGE_DEF_LABEL, m.string("Scope")),
        (layout::PAGE_DEF_SHORT_LABEL, m.string("SCP")),
        (layout::PAGE_DEF_FLAGS, 1),
        (layout::PAGE_DEF_DRAW, CODE),
        (layout::PAGE_DEF_INPUT, CODE + 2),
        (layout::PAGE_DEF_ARG, 9),
        (layout::PAGE_DEF_BINDS, binds(layout::BIND_PARAM, 1)),
        (layout::PAGE_DEF_BINDS + 4, binds(layout::BIND_LOCAL, 3)),
    ];
    Tables {
        machines: std::vec![machine],
        effects: std::vec![effect],
        parameters: std::vec![decay, tone, mix, mode],
        pages: std::vec![page],
    }
}

/// Lay the tables out: the addresses of the entries of each.
fn lay(m: &mut Made, t: &Tables) -> [Vec<u32>; 4] {
    [
        m.table("dk_module_machines", layout::MACHINE_DEF_BYTES, &t.machines),
        m.table("dk_module_effects", layout::EFFECT_DEF_BYTES, &t.effects),
        m.table(
            "dk_module_parameters",
            layout::PARAMETER_DEF_BYTES,
            &t.parameters,
        ),
        m.table("dk_module_pages", layout::PAGE_DEF_BYTES, &t.pages),
    ]
}

/// The refusal of the full module with one change, as (table, entry, reason).
fn refusal(change: impl FnOnce(&mut Made, &mut Tables)) -> Option<(u32, u32, u32)> {
    let mut m = Made::new();
    let mut t = full(&mut m);
    change(&mut m, &mut t);
    lay(&mut m, &t);
    m.read().err().map(|r| {
        let [table, entry, reason] = r.log_args();
        (table, entry, reason)
    })
}

/// `fields` with `field` set to `word`.
fn set(fields: &mut Fields, field: u32, word: u32) {
    fields.retain(|f| f.0 != field);
    fields.push((field, word));
}

#[test]
fn each_kind_is_decoded() {
    let mut m = Made::new();
    let t = full(&mut m);
    lay(&mut m, &t);
    let d = m.read().unwrap().expect("tables");
    let counts = d.counts();
    assert_eq!(
        (
            counts.machines,
            counts.effects,
            counts.parameters,
            counts.pages
        ),
        (1, 1, 4, 1)
    );

    let mut machine = DeclaredMachine::EMPTY;
    d.entry(0, Wanted::Machine(&mut machine)).unwrap();
    assert_eq!(machine.id, name_hash_bytes(b"pluck"));
    assert_eq!(text(&machine.label), b"Pluck");
    assert_eq!(text(&machine.short_label), b"PLK");

    let mut effect = DeclaredEffect::EMPTY;
    d.entry(0, Wanted::Effect(&mut effect)).unwrap();
    assert_eq!(text(&effect.short_label), b"ECH");
    assert_eq!(
        (
            effect.routes,
            effect.route_def,
            effect.mix_def,
            effect.flags
        ),
        (3, 2, 64, 1)
    );

    let mut p = DeclaredParameter::EMPTY;
    d.entry(0, Wanted::Parameter(&mut p)).unwrap();
    assert_eq!(p.id, name_hash_bytes(b"decay"));
    assert_eq!(
        (p.unit_kind, p.unit, p.above),
        (unit_kind::MACHINE, 0, NONE)
    );
    assert_eq!((p.min, p.max, p.def), (1 << 8, 127 << 8, 64 << 8));
    assert_eq!((p.feel, p.role, p.flags), (5, 1, 1));
    assert_eq!((p.glyph, p.on_click, p.arg), (GLYPH, CODE, 7));
    assert_eq!(text(&p.label), b"Label");
    d.entry(1, Wanted::Parameter(&mut p)).unwrap();
    assert_eq!((p.above, p.min_gap, p.glyph), (0, 4, 0));
    d.entry(2, Wanted::Parameter(&mut p)).unwrap();
    assert_eq!((p.unit_kind, p.unit, p.display), (unit_kind::EFFECT, 0, 1));
    assert_eq!(p.dsp, [0f32.to_bits(), 2f32.to_bits(), 1f32.to_bits()]);
    d.entry(3, Wanted::Parameter(&mut p)).unwrap();
    assert_eq!(
        (p.unit_kind, p.unit, p.scope),
        (unit_kind::SETTING, NONE, 2)
    );

    let mut page = DeclaredPage::EMPTY;
    d.entry(0, Wanted::Page(&mut page)).unwrap();
    assert_eq!((page.machine, page.flags, page.arg), (0, 1, 9));
    assert_eq!((page.draw, page.input), (CODE, CODE + 2));
    assert_eq!(page.binds[0], DeclaredBind { kind: 1, index: 1 });
    assert_eq!(page.binds[1], DeclaredBind { kind: 2, index: 3 });
    assert_eq!(page.binds[2], DeclaredBind::default());
    assert_eq!(text(&page.label), b"Scope");
}

#[test]
fn a_module_without_tables_or_with_empty_ones_holds_nothing() {
    assert_eq!(Made::new().read().unwrap(), None);
    let mut m = Made::new();
    m.table("dk_module_machines", layout::MACHINE_DEF_BYTES, &[]);
    assert_eq!(m.read().unwrap(), None);
}

#[test]
fn a_table_that_does_not_read_is_refused_by_name() {
    let table = |count: u32, stride: u32, with_count: bool| {
        let mut m = Made::new();
        let first = m.take(64);
        m.word(first, stride);
        m.export("dk_module_machines", first);
        if with_count {
            let at = m.take(4);
            m.word(at, count);
            m.export("dk_module_machines_count", at);
        }
        m.read().unwrap_err().log_args()
    };
    let whole = |reason: Reason| [1, u32::MAX, reason as u32];
    assert_eq!(table(1, 16, false), whole(Reason::NotWhole));
    assert_eq!(table(1000, 16, true), whole(Reason::OverLimit));
    assert_eq!(table(1, 4, true), whole(Reason::BadStride));
    assert_eq!(table(2, 0xfff0, true), whole(Reason::BadStride));
    // two entries of a given size, the second one past the image
    let mut m = Made::new();
    let count = m.take(4);
    m.word(count, 2);
    let first = BASE + SIZE - layout::MACHINE_DEF_BYTES;
    m.word(first, layout::MACHINE_DEF_BYTES);
    m.export("dk_module_machines", first);
    m.export("dk_module_machines_count", count);
    assert_eq!(m.read().unwrap_err().log_args(), whole(Reason::NotWhole));
}

/// A word is read at an even address only, so a table that starts at an odd one is none.
#[test]
fn a_table_at_an_odd_address_is_refused() {
    let mut m = Made::new();
    let first = m.take(64);
    let count = m.take(4);
    m.word(count, 1);
    m.export("dk_module_machines", first + 1);
    m.export("dk_module_machines_count", count);
    assert_eq!(
        m.read().unwrap_err().log_args(),
        [1, u32::MAX, Reason::NotWhole as u32]
    );
}

#[test]
fn a_damaged_entry_is_refused_by_name() {
    use Reason::*;
    let at = |table: u32, entry: u32, reason: Reason| Some((table, entry, reason as u32));
    assert_eq!(refusal(|_, _| {}), None);
    assert_eq!(
        refusal(|_, t| set(&mut t.machines[0], layout::IDENTITY_DEF_ID, BASE + SIZE)),
        at(1, 0, Unreadable)
    );
    assert_eq!(
        refusal(|m, t| {
            let long = m.string("ABCD");
            set(&mut t.effects[0], layout::IDENTITY_DEF_SHORT_LABEL, long)
        }),
        at(2, 0, TextTooLong)
    );
    assert_eq!(
        refusal(|_, t| set(
            &mut t.parameters[0],
            layout::PARAMETER_DEF_ON_CLICK,
            CODE + 1
        )),
        at(3, 0, Unreadable)
    );
    assert_eq!(
        refusal(|_, t| set(&mut t.parameters[0], layout::PARAMETER_DEF_GLYPH, GLYPH + 1)),
        at(3, 0, BadPointer)
    );
    assert_eq!(
        refusal(|_, t| set(&mut t.pages[0], layout::PAGE_DEF_DRAW, 0)),
        at(4, 0, BadPointer)
    );
    assert_eq!(
        refusal(|m, t| {
            let nope = m.string("nope");
            set(&mut t.parameters[0], layout::PARAMETER_DEF_UNIT, nope)
        }),
        at(3, 0, BadReference)
    );
    // `above` names an earlier parameter of the same unit: a later one is none
    assert_eq!(
        refusal(|m, t| {
            let tone = m.string("tone");
            set(&mut t.parameters[0], layout::PARAMETER_DEF_ABOVE, tone)
        }),
        at(3, 0, BadReference)
    );
    assert_eq!(
        refusal(|m, t| {
            let echo = m.string("echo");
            set(&mut t.pages[0], layout::PAGE_DEF_UNIT, echo)
        }),
        at(4, 0, BadReference)
    );
    // a bind past the parameters, then one to a parameter of another unit
    for index in [9, 2] {
        assert_eq!(
            refusal(|_, t| set(
                &mut t.pages[0],
                layout::PAGE_DEF_BINDS,
                1 << 24 | index << 16
            )),
            at(4, 0, BadReference)
        );
    }
}

/// A module can write to its own image after its load: an entry it damaged is not given.
#[test]
fn an_entry_damaged_since_the_read_is_not_given() {
    let mut m = Made::new();
    let t = full(&mut m);
    let [machines, ..] = lay(&mut m, &t);
    let d = m.read().unwrap().unwrap();
    m.word(machines[0] + layout::IDENTITY_DEF_LABEL, BASE + SIZE);
    let mut machine = DeclaredMachine::EMPTY;
    assert_eq!(
        d.entry(0, Wanted::Machine(&mut machine)),
        Err(Reason::Unreadable)
    );
}

/// The texts of the knob page of `unit`: a page with no draw and no input.
fn knob_texts(m: &mut Made, unit: &str) -> Fields {
    std::vec![
        (layout::PAGE_DEF_UNIT, m.string(unit)),
        (layout::PAGE_DEF_LABEL, m.string("Pluck")),
        (layout::PAGE_DEF_SHORT_LABEL, m.string("PLUCK")),
    ]
}

#[test]
fn the_texts_of_a_knob_page_are_decoded_and_judged_as_the_packer_judges_them() {
    let mut made = Made::new();
    let mut tables = full(&mut made);
    tables.pages.push(knob_texts(&mut made, "pluck"));
    lay(&mut made, &tables);
    let d = made.read().unwrap().unwrap();
    let mut page = DeclaredPage::EMPTY;
    d.entry(1, Wanted::Page(&mut page)).unwrap();
    assert_eq!((page.machine, page.draw, page.input), (0, 0, 0));
    assert_eq!(text(&page.short_label), b"PLUCK");

    let refused = |change: fn(&mut Made, &mut Tables)| {
        refusal(|m, t| {
            let page = knob_texts(m, "pluck");
            t.pages = std::vec![page];
            change(m, t)
        })
        .map(|(table, entry, reason)| (table, entry, reason))
    };
    assert_eq!(refused(|_, _| {}), None);
    let second = |m: &mut Made, t: &mut Tables| t.pages.push(knob_texts(m, "pluck"));
    assert_eq!(refused(second), Some((4, 1, Reason::BadReference as u32)));
    for field in [
        (layout::PAGE_DEF_FLAGS, 1),
        (layout::PAGE_DEF_ARG, 3),
        (layout::PAGE_DEF_BINDS, layout::BIND_LOCAL << 24),
    ] {
        let got = refusal(|m, t| {
            t.pages = std::vec![knob_texts(m, "pluck")];
            set(&mut t.pages[0], field.0, field.1);
        });
        assert_eq!(got, Some((4, 0, Reason::BadReference as u32)), "{field:?}");
    }
    let no_knob = |_: &mut Made, t: &mut Tables| {
        t.parameters.retain(|_| false);
    };
    assert_eq!(refused(no_knob), Some((4, 0, Reason::BadReference as u32)));
    // one of the two callbacks is neither
    let only_input =
        |_: &mut Made, t: &mut Tables| set(&mut t.pages[0], layout::PAGE_DEF_INPUT, CODE);
    assert_eq!(refused(only_input), Some((4, 0, Reason::BadPointer as u32)));
}

#[test]
fn a_parameter_table_is_read_at_each_size_given_out_and_at_no_other() {
    let read = |stride| {
        let mut m = Made::new();
        let t = full(&mut m);
        m.table("dk_module_machines", layout::MACHINE_DEF_BYTES, &t.machines);
        m.table("dk_module_effects", layout::EFFECT_DEF_BYTES, &t.effects);
        m.table("dk_module_parameters", stride, &t.parameters);
        m.table("dk_module_pages", layout::PAGE_DEF_BYTES, &t.pages);
        m.read().err().map(|r| r.log_args())
    };
    assert_eq!(read(layout::PARAMETER_DEF_V1_BYTES), None);
    assert_eq!(read(layout::PARAMETER_DEF_BYTES), None);
    let bad = Some([3, u32::MAX, Reason::BadStride as u32]);
    for stride in [68, 76, 88] {
        assert_eq!(read(stride), bad, "{stride}");
    }
}
