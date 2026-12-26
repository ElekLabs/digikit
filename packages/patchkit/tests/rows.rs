//! `core/rows` (runtime/platform/rows): the parameter table reservation, host checks without firmware.
//!
//! - the reserved rows are one count from the device file (`[limits]`), and no other module reserves parameter rows;
//! - the row expressions and the write ops of the manifest against an independent row builder (finding 02);
//! - the `pf_t2` routine of the committed object on the ColdFire core (an added code answers with its template's code);
//! - `rows_info` (version, blocks, recipe, cap words) of the committed object against the device file.

use coldfire::{Bus, BusError, Cpu};
use patchkit::dko::Dko;
use patchkit::expr::{self, Env};
use patchkit::link;
use patchkit::module::{Library, Module};
use std::collections::BTreeMap;

mod common;

fn rows_module(lib: &Library) -> &Module {
    lib.get("core/rows").expect("core/rows is in the library")
}

/// The devices core/rows has an object for.
fn devices(m: &Module) -> Vec<String> {
    let mut v: Vec<String> = m
        .manifest
        .object
        .iter()
        .flat_map(|o| o.devices.clone())
        .collect();
    v.sort();
    v.dedup();
    v
}

fn stock_edit_devices(m: &Module) -> &[String] {
    &m.manifest
        .registry
        .iter()
        .find(|reg| reg.name == "param_edits")
        .unwrap()
        .devices
}

// ---- the row expressions -------------------------------------------------------------------------------------------

const TABLE: i64 = 0x4020_0000;

/// Stock parameter table of `count` rows with distinctive words.
fn stock_table(count: usize, words: usize) -> Vec<u8> {
    let mut out = vec![];
    for r in 0..count as u32 {
        for w in 0..words as u32 {
            let v = r
                .wrapping_mul(0x0101_0101)
                .wrapping_add(w.wrapping_mul(0x0007_0001));
            out.extend_from_slice(&v.to_be_bytes());
        }
    }
    out
}

/// Names and bytes an expression of the manifest reads; `this` is one anchor address.
struct Ctx<'a> {
    anchors: BTreeMap<&'a str, i64>,
    symbols: BTreeMap<&'a str, i64>,
    mem: Vec<(i64, Vec<u8>)>,
    fields: BTreeMap<&'a str, i64>,
}

impl Env for Ctx<'_> {
    fn symbol(&self, name: &str) -> Option<i64> {
        self.symbols.get(name).copied()
    }
    fn field(&self, name: &str) -> Option<i64> {
        self.fields.get(name).copied()
    }
    fn image(&self, anchor: &str, off: i64, width: u8) -> patchkit::Result<i64> {
        let at = self.anchors[anchor] + off;
        for (base, bytes) in &self.mem {
            if at >= *base && at + width as i64 <= *base + bytes.len() as i64 {
                let s = (at - base) as usize;
                let mut v = 0i64;
                for b in &bytes[s..s + width as usize] {
                    v = v << 8 | *b as i64;
                }
                return Ok(v);
            }
        }
        panic!("read of {width} bytes at {at:#x}: outside the stock bytes");
    }
}

fn word(table: &[u8], row: usize, row_bytes: usize, off: usize) -> i64 {
    let at = row * row_bytes + off;
    u32::from_be_bytes(table[at..at + 4].try_into().unwrap()) as i64
}

/// The appended row of a parameter, word by word, written out independently of the manifest (finding 02: one device's
/// rows are mirrored over the eight descriptor slots, the other's carry the sound-array slot itself).
fn expected_row(
    sound_array_slot: bool,
    table: &[u8],
    row_bytes: usize,
    t: usize,
    slot: i64,
    min: i64,
    max: i64,
    default: i64,
    name: i64,
    short: i64,
) -> Vec<i64> {
    let w = |off| word(table, t, row_bytes, off);
    if sound_array_slot {
        let mut row = vec![
            w(0),
            slot,
            min,
            max,
            default,
            w(0x14),
            w(0x18),
            w(0x1c),
            w(0x20),
            w(0x24),
            name,
            w(0x2c),
            short,
        ];
        if row_bytes == 60 {
            row.extend([w(0x34), w(0x38)]);
        }
        return row;
    }
    let mirror = 25 + slot + (slot >> 2) * 2;
    let cc = if slot == 3 { 0xffff } else { 0x10 + slot };
    vec![
        w(0),
        mirror,
        min,
        max,
        default,
        w(0x14),
        cc << 16 | (w(0x18) & 0xffff),
        0x80 + slot,
        w(0x20),
        w(0x24),
        name,
        w(0x2c),
        short,
        w(0x34),
        w(0x38),
    ]
}

#[test]
fn the_row_expressions_match_an_independent_row_builder() {
    let lib = common::library::committed_repo();
    let rows = rows_module(&lib);
    let sections: Vec<_> = rows
        .manifest
        .section
        .iter()
        .filter(|s| s.name == "pf_table")
        .collect();
    assert!(!sections.is_empty());
    for sec in sections {
        let dev = sec.devices.first().expect("pf_table names its device");
        let append = sec.append.as_ref().expect("pf_table appends rows");
        let row_bytes = if sec.from.len.is_some() { 60 } else { 52 };
        assert_eq!(append.row.len() * 4, row_bytes, "{dev}");
        let table = stock_table(0x113, row_bytes / 4);
        // a section either mirrors the slots or takes the sound-array slot itself (25 ..= 64)
        let sound_array_slot = append.row[1].text() == "$slot";
        // or the knob position through the device's frame groups ([modules.frame]: finding 173), the rest of the row as for a sound-array slot
        let framed = append.row[1].text().starts_with("18 + $slot");
        for template in [0usize, 0xd1, 0x112] {
            for slot in 0..8i64 {
                let ctx = Ctx {
                    anchors: [("cf.param.data.descriptor_table", TABLE)].into(),
                    symbols: BTreeMap::new(),
                    mem: vec![(TABLE, table.clone())],
                    fields: [
                        ("template", template as i64),
                        ("slot", slot),
                        ("min", 0),
                        ("max", 0x7f00),
                        ("default", 0x4000),
                        ("name", 0x47f0_0010),
                        ("short", 0x47f0_0020),
                    ]
                    .into(),
                };
                let got: Vec<i64> = append
                    .row
                    .iter()
                    .map(|e| expr::eval_str(&e.text(), &ctx).unwrap() & 0xffff_ffff)
                    .collect();
                let want = expected_row(
                    sound_array_slot || framed,
                    &table,
                    row_bytes,
                    template,
                    if framed { 18 + slot + slot / 6 } else { slot },
                    0,
                    0x7f00,
                    0x4000,
                    0x47f0_0010,
                    0x47f0_0020,
                );
                assert_eq!(got, want, "{dev} template {template:#x} slot {slot}");
            }
        }
        // the copied length is the stock count, read from the accessor's compare immediate
        let Some(len) = sec.from.len.as_ref().map(|len| len.text()) else {
            continue; // this port hashes the complete source table in its data anchor
        };
        let ctx = Ctx {
            anchors: [("cf.param.fn.value_class", 0x2000)].into(),
            symbols: BTreeMap::new(),
            mem: vec![(0x2006, 0x113u32.to_be_bytes().to_vec())],
            fields: BTreeMap::new(),
        };
        assert_eq!(expr::eval_str(&len, &ctx).unwrap(), 0x113 * 60, "{dev}");
    }
}

#[test]
fn the_reference_and_bound_writes_move_every_reader_into_the_copy() {
    let lib = common::library::committed_repo();
    let rows = rows_module(&lib);
    for dev in stock_edit_devices(rows) {
        let write = |anchors: &str| {
            let ops: Vec<_> = rows
                .manifest
                .op
                .iter()
                .filter(|o| o.anchors.as_deref() == Some(anchors) && o.devices.contains(dev))
                .collect();
            assert_eq!(ops.len(), 1, "{dev} {anchors}");
            ops[0]
        };
        // a reference into the stock table is repointed at the same offset of the copy
        let refs = write("cf.param.sites.descriptor_table.ref.*");
        assert_eq!((refs.offset, refs.width), (0, Some(4)), "{dev}");
        let old = TABLE as u32 + 120;
        let ctx = Ctx {
            anchors: [("this", 0x1000), ("cf.param.data.descriptor_table", TABLE)].into(),
            symbols: [
                ("pf_table", 0x47f0_0000),
                ("cf.param.data.descriptor_table", TABLE),
            ]
            .into(),
            mem: vec![(0x1000, old.to_be_bytes().to_vec())],
            fields: BTreeMap::new(),
        };
        let v = expr::eval_str(&refs.value.as_ref().unwrap().text(), &ctx).unwrap();
        assert_eq!(v, 0x47f0_0000 + 120, "{dev}");
        // a clamp bound `cmpi.l #N,Dn` (the immediate at +2) grows by the number of added rows
        let bounds = write("cf.param.sites.descriptor_table.bound.*");
        assert_eq!((bounds.offset, bounds.width), (2, Some(4)), "{dev}");
        let ctx = Ctx {
            anchors: [("this", 0x2000)].into(),
            symbols: [("params.count", 3)].into(),
            mem: vec![(0x2002, 0x113u32.to_be_bytes().to_vec())],
            fields: BTreeMap::new(),
        };
        let v = expr::eval_str(&bounds.value.as_ref().unwrap().text(), &ctx).unwrap();
        assert_eq!(v, 0x113 + 3, "{dev}");
    }
}

// ---- the object on the ColdFire core -------------------------------------------------------------------------------

struct Ram(Vec<u8>);

impl Bus for Ram {
    fn read8(&mut self, addr: u32) -> Result<u8, BusError> {
        self.0
            .get(addr as usize)
            .copied()
            .ok_or(BusError { addr, write: false })
    }
    fn read16(&mut self, addr: u32) -> Result<u16, BusError> {
        Ok(u16::from_be_bytes([
            self.read8(addr)?,
            self.read8(addr + 1)?,
        ]))
    }
    fn read32(&mut self, addr: u32) -> Result<u32, BusError> {
        Ok(u32::from_be_bytes([
            self.read8(addr)?,
            self.read8(addr + 1)?,
            self.read8(addr + 2)?,
            self.read8(addr + 3)?,
        ]))
    }
    fn write8(&mut self, addr: u32, value: u8) -> Result<(), BusError> {
        *self
            .0
            .get_mut(addr as usize)
            .ok_or(BusError { addr, write: true })? = value;
        Ok(())
    }
    fn write16(&mut self, addr: u32, value: u16) -> Result<(), BusError> {
        for (i, b) in value.to_be_bytes().iter().enumerate() {
            self.write8(addr + i as u32, *b)?;
        }
        Ok(())
    }
    fn write32(&mut self, addr: u32, value: u32) -> Result<(), BusError> {
        for (i, b) in value.to_be_bytes().iter().enumerate() {
            self.write8(addr + i as u32, *b)?;
        }
        Ok(())
    }
}

const FIRST: u32 = 0x113;
const ROWS: u32 = 0x8000;
const EDITS: u32 = 0x9000;
const TAIL: u32 = 0xa000;
const ROW_SIZE: u32 = 28;
const BASE: u64 = 0x1000;

/// Registry row layouts of the manifest: the byte offset of a field.
fn field_offset(m: &Module, registry: &str, field: &str) -> u32 {
    let r = m
        .manifest
        .registry
        .iter()
        .find(|r| r.name == registry)
        .unwrap();
    4 * r.field.iter().position(|f| f.name == field).unwrap() as u32
}

/// The object of `dev` named `stem`, linked at `BASE` with `externs` by the name the object uses.
fn linked(m: &Module, dev: &str, stem: &str, externs: &BTreeMap<String, u64>) -> link::Linked {
    let (o, dko): (_, &Dko) = m
        .manifest
        .object
        .iter()
        .zip(&m.objects)
        .find(|(o, _)| o.path.contains(stem) && o.devices.iter().any(|d| d == dev))
        .unwrap_or_else(|| panic!("no {stem} object for {dev}"));
    // the object's own names for its externs: the manifest maps each to a symbol of the image
    let _ = o;
    link::link(dko, BASE, externs).unwrap()
}

/// What `pf_t2` makes of `code`, with `stock_edits` rows of (code, class) behind `ROWS` templates.
fn run_pf_t2(
    m: &Module,
    dev: &str,
    templates: &[u32],
    edits: &[(u32, u32)],
    code: u32,
) -> (u32, u32, u32, u32) {
    let externs: BTreeMap<String, u64> = [
        ("_pf_first", FIRST as u64),
        ("_pf_count", templates.len() as u64),
        ("_pf_rows", ROWS as u64),
        ("_pf_rowsize", ROW_SIZE as u64),
        ("_pe_count", edits.len() as u64),
        ("_pe_rows", EDITS as u64),
        ("_pe_rowsize", ROW_SIZE as u64),
        ("_pf_t_t2", TAIL as u64),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v))
    .collect();
    let l = linked(m, dev, "params", &externs);
    let mut ram = Ram(vec![0; 0x10000]);
    ram.0[BASE as usize..BASE as usize + l.image.len()].copy_from_slice(&l.image);
    let template_at = field_offset(m, "params", "template");
    for (i, t) in templates.iter().enumerate() {
        ram.write32(ROWS + i as u32 * ROW_SIZE + template_at, *t)
            .unwrap();
    }
    let (code_at, class_at) = (
        field_offset(m, "param_edits", "code"),
        field_offset(m, "param_edits", "class"),
    );
    for (i, (c, k)) in edits.iter().enumerate() {
        ram.write32(EDITS + i as u32 * ROW_SIZE + code_at, *c)
            .unwrap();
        ram.write32(EDITS + i as u32 * ROW_SIZE + class_at, *k)
            .unwrap();
    }
    let mut cpu = Cpu::new();
    cpu.pc = l.symbols["pf_t2"] as u32;
    cpu.sr = 0x2700;
    cpu.a[7] = 0xf000;
    cpu.d[0] = code;
    cpu.d[1] = 5;
    cpu.a[0] = 9;
    for _ in 0..200 {
        if cpu.pc == TAIL {
            break;
        }
        cpu.step(&mut ram).unwrap();
        assert_eq!(cpu.last_exception, None);
    }
    assert_eq!(cpu.pc, TAIL, "pf_t2 of {dev} must leave through its tail");
    (cpu.d[0], cpu.d[1], cpu.a[0], cpu.a[7])
}

#[test]
fn an_added_code_answers_with_its_template_and_other_codes_are_kept() {
    let lib = common::library::committed_repo();
    let m = rows_module(&lib);
    let templates = [0xd1, 0x20, 0x112];
    for dev in stock_edit_devices(m) {
        for code in [0, 0x112, FIRST + 3, 0x1000] {
            // below the first added code and past the last: unchanged, and nothing else of the caller changes
            assert_eq!(
                run_pf_t2(m, dev, &templates, &[], code),
                (code, 5, 9, 0xf000),
                "{dev} {code:#x}"
            );
        }
        for (k, t) in templates.iter().enumerate() {
            assert_eq!(
                run_pf_t2(m, dev, &templates, &[], FIRST + k as u32),
                (*t, 5, 9, 0xf000),
                "{dev} added {k}"
            );
        }
    }
}

#[test]
fn an_edited_stock_code_answers_with_its_class() {
    let lib = common::library::committed_repo();
    let m = rows_module(&lib);
    let templates = [0xd1, 0x20, 0x112];
    let edits = [(0x103, 0xd1), (0x20, 0)];
    for dev in stock_edit_devices(m) {
        // an edit with a class: the code's knob cell is drawn as that class; an edit without one, a code with no edit and an added code are as before
        let r = |code| run_pf_t2(m, dev, &templates, &edits, code).0;
        assert_eq!(r(0x103), 0xd1, "{dev}");
        assert_eq!(r(0x20), 0x20, "{dev}");
        assert_eq!(r(0x102), 0x102, "{dev}");
        assert_eq!(r(FIRST), 0xd1, "{dev}");
        assert_eq!(r(FIRST + 2), 0x112, "{dev}");
    }
}

#[test]
fn value_class_hook_only_remaps_codes_inside_its_reservation() {
    let lib = common::library::committed_repo();
    let m = rows_module(&lib);
    let dev = m
        .manifest
        .object
        .iter()
        .find(|o| o.externs.contains_key("_pf_tail"))
        .and_then(|o| o.devices.first())
        .unwrap();
    let first = 505u32;
    let externs = [
        ("_pf_first", first as u64),
        ("_pf_count", 2),
        ("_pf_rows", ROWS as u64),
        ("_pf_rowsize", ROW_SIZE as u64),
        ("_pf_tail", TAIL as u64),
        ("_pf_tail_b", TAIL as u64),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v))
    .collect();
    let l = linked(m, dev, "params", &externs);
    let mut ram = Ram(vec![0; 0x10000]);
    ram.0[BASE as usize..BASE as usize + l.image.len()].copy_from_slice(&l.image);
    let template = field_offset(m, "params", "template");
    ram.write32(ROWS + template, 213).unwrap();
    ram.write32(ROWS + ROW_SIZE + template, 12).unwrap();
    for (code, expected) in [
        (0, 0),
        (504, 504),
        (505, 213),
        (506, 12),
        (507, 507),
        (u32::MAX, u32::MAX),
    ] {
        let mut cpu = Cpu::new();
        cpu.pc = l.symbols["pf_value_class"] as u32;
        cpu.sr = 0x2700;
        cpu.d[0] = 0x1234;
        cpu.d[1] = code;
        cpu.a[0] = 0x5678;
        cpu.a[7] = 0xf000;
        for _ in 0..20 {
            if cpu.pc == TAIL {
                break;
            }
            cpu.step(&mut ram).unwrap();
            assert_eq!(cpu.last_exception, None);
        }
        assert_eq!(cpu.pc, TAIL, "code {code}");
        assert_eq!(
            (cpu.d[0], cpu.d[1], cpu.a[0], cpu.a[7]),
            (0x1234, expected, 0x5678, 0xf000)
        );
    }
}

/// The stubs the machine-hooks object calls: the firmware's memcpy and its default sound of a track.
const COPY: u32 = 0x8200;
const DEFAULT_SOUND: u32 = 0x8300;

/// The externs of the machine-hooks object with `first` as the first run-time type.
fn hook_externs(first: u32) -> BTreeMap<String, u64> {
    [
        ("_ts_first", first),
        ("_ts_return", TAIL),
        ("_ks_return", TAIL),
        ("_ps_return", TAIL),
        ("_pu_return", TAIL + 2),
        ("_copy", COPY),
        ("_default_sound", DEFAULT_SOUND),
        ("_gn_stock", 64),
        ("_gn_tail", TAIL),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), u64::from(v)))
    .collect()
}

/// What `mf_track_type_store` of the machine-hooks object does for `byte` on `track`: the byte of the track in the type array afterwards (the array starts at `ARRAY`
/// with `0xee` in every cell) and the register the firmware continues with (the track number in D0).
fn run_track_type_store(m: &Module, dev: &str, first: u32, track: u32, byte: u8) -> (u8, u32) {
    const ARRAY: u32 = 0x8000;
    const SOURCE: u32 = 0x8100;
    let l = linked(m, dev, "machine-hooks", &hook_externs(first));
    let mut ram = Ram(vec![0; 0x10000]);
    ram.0[BASE as usize..BASE as usize + l.image.len()].copy_from_slice(&l.image);
    ram.0[ARRAY as usize..ARRAY as usize + 12].fill(0xee);
    ram.write8(SOURCE, byte).unwrap();
    let mut cpu = Cpu::new();
    cpu.pc = l.symbols["mf_track_type_store"] as u32;
    cpu.sr = 0x2700;
    cpu.a[0] = ARRAY;
    cpu.a[1] = SOURCE;
    cpu.d[2] = track;
    cpu.a[7] = 0xf000;
    for _ in 0..20 {
        if cpu.pc == TAIL {
            break;
        }
        cpu.step(&mut ram).unwrap();
        assert_eq!(cpu.last_exception, None);
    }
    assert_eq!(cpu.pc, TAIL, "{dev} track {track} byte {byte:#x}");
    (ram.read8(ARRAY + track).unwrap(), cpu.d[0])
}

/// What `mf_kit_sound` answers for a sound of `byte` on `track` when the sound loader it calls (A4, here a stub) answers `loaded`: the D0 byte the kit loader tests. The two
/// arguments of the loader stay on the stack, as after the displaced `jsr`.
fn run_kit_sound(m: &Module, dev: &str, first: u32, track: u32, byte: u8, loaded: u8) -> u8 {
    const LOADER: u32 = 0x8000;
    const SOUND: u32 = 0x8100;
    const STORED: u32 = 0x8400;
    let l = linked(m, dev, "machine-hooks", &hook_externs(first));
    let mut ram = Ram(vec![0; 0x10000]);
    ram.0[BASE as usize..BASE as usize + l.image.len()].copy_from_slice(&l.image);
    // moveq #loaded,d0; rts
    ram.0[LOADER as usize..LOADER as usize + 4].copy_from_slice(&[0x70, loaded, 0x4e, 0x75]);
    ram.write8(SOUND + 0xa2, byte).unwrap();
    let mut cpu = Cpu::new();
    cpu.pc = l.symbols["mf_kit_sound"] as u32;
    cpu.sr = 0x2700;
    cpu.a[4] = LOADER;
    cpu.d[2] = track;
    cpu.d[3] = SOUND;
    cpu.d[4] = STORED;
    cpu.a[7] = 0xf000;
    for _ in 0..30 {
        if cpu.pc == TAIL {
            break;
        }
        cpu.step(&mut ram).unwrap();
        assert_eq!(cpu.last_exception, None);
    }
    assert_eq!(cpu.pc, TAIL, "{dev} track {track} byte {byte:#x}");
    assert_eq!(cpu.a[7], 0xf000 - 8, "the loader's two arguments");
    assert_eq!(
        (
            ram.read32(cpu.a[7]).unwrap(),
            ram.read32(cpu.a[7] + 4).unwrap()
        ),
        (SOUND, STORED)
    );
    assert_eq!((cpu.d[2], cpu.d[3]), (track, SOUND));
    cpu.d[0] as u8
}

#[test]
fn a_kit_load_fails_a_run_time_type_on_a_track_that_can_hold_none() {
    let lib = common::library::committed_repo();
    let m = rows_module(&lib);
    let dev = m
        .manifest
        .object
        .iter()
        .find(|o| o.path.contains("machine-hooks"))
        .and_then(|o| o.devices.first())
        .unwrap();
    // (track, type byte, the loader's answer, the answer the kit loader sees): the device's 8 digital tracks take any type
    for (track, byte, loaded, answer) in [
        (8, 64, 1, 0),
        (11, 71, 1, 0),
        (8, 44, 1, 1),
        (9, 0, 1, 1),
        (7, 64, 1, 1),
        (0, 71, 1, 1),
        (3, 5, 0, 0),
        (9, 5, 0, 0),
    ] {
        assert_eq!(
            run_kit_sound(m, dev, 64, track, byte, loaded),
            answer,
            "track {track} byte {byte:#x} loaded {loaded}"
        );
    }
}

/// What a paste hook (`entry`) calls for a source sound of `byte` pasted on `track`, with stubs for the firmware's memcpy and default sound: the call's address and its two
/// first arguments. The hook returns to `back` with the displaced call's stack as it found it.
fn run_paste(
    m: &Module,
    dev: &str,
    entry: &str,
    back: u32,
    track: u32,
    byte: u8,
) -> (u32, u32, u32) {
    const SP: u32 = 0xf000;
    const FRAME: u32 = 0xe000;
    const DST: u32 = 0x8100;
    const SRC: u32 = 0x8600;
    let l = linked(m, dev, "machine-hooks", &hook_externs(64));
    let mut ram = Ram(vec![0; 0x10000]);
    ram.0[BASE as usize..BASE as usize + l.image.len()].copy_from_slice(&l.image);
    ram.write8(SRC + 0xa2, byte).unwrap();
    for (at, v) in [
        (SP, DST),
        (SP + 4, SRC),
        (SP + 8, 0x123),
        (FRAME + 12, track),
    ] {
        ram.write32(at, v).unwrap();
    }
    let mut cpu = Cpu::new();
    cpu.pc = l.symbols[entry] as u32;
    cpu.sr = 0x2700;
    cpu.a[6] = FRAME;
    cpu.a[7] = SP;
    let mut call = None;
    for _ in 0..30 {
        if cpu.pc == back {
            break;
        }
        if cpu.pc == COPY || cpu.pc == DEFAULT_SOUND {
            call = Some((
                cpu.pc,
                ram.read32(cpu.a[7] + 4).unwrap(),
                ram.read32(cpu.a[7] + 8).unwrap(),
            ));
            // rts
            cpu.pc = ram.read32(cpu.a[7]).unwrap();
            cpu.a[7] += 4;
            continue;
        }
        cpu.step(&mut ram).unwrap();
        assert_eq!(cpu.last_exception, None);
    }
    assert_eq!(cpu.pc, back, "{dev} {entry} track {track} byte {byte:#x}");
    assert_eq!(cpu.a[7], SP, "the displaced call's arguments");
    call.expect("the copy or the default sound")
}

#[test]
fn a_paste_gives_the_default_sound_for_a_run_time_type_on_a_track_that_can_hold_none() {
    let lib = common::library::committed_repo();
    let m = rows_module(&lib);
    let dev = m
        .manifest
        .object
        .iter()
        .find(|o| o.path.contains("machine-hooks"))
        .and_then(|o| o.devices.first())
        .unwrap();
    for (entry, back) in [("mf_paste_sound", TAIL), ("mf_paste_sound_undo", TAIL + 2)] {
        for (track, byte) in [(8, 64), (11, 71)] {
            assert_eq!(
                run_paste(&m, dev, entry, back, track, byte),
                (DEFAULT_SOUND, 0x8100, track),
                "{entry} track {track} byte {byte}"
            );
        }
        // a stock sound on an analog track, and ours on a digital track, are copied as stock does
        for (track, byte) in [(8, 44), (9, 0), (7, 64), (0, 71)] {
            assert_eq!(
                run_paste(&m, dev, entry, back, track, byte),
                (COPY, 0x8100, 0x8600),
                "{entry} track {track} byte {byte}"
            );
        }
    }
}

#[test]
fn an_analog_track_never_takes_a_run_time_type_and_a_digital_track_takes_any() {
    let lib = common::library::committed_repo();
    let m = rows_module(&lib);
    // the device whose machine-hooks object carries the guard (the one device that has one)
    let dev = m
        .manifest
        .object
        .iter()
        .find(|o| o.path.contains("machine-hooks"))
        .and_then(|o| o.devices.first())
        .unwrap();
    let first = 64;
    // (track, type byte, stored): tracks 0 .. 7 take any byte, tracks 8 .. 11 only a signed byte below the first run-time type
    for (track, byte, stored) in [
        (9, 64, false),
        (9, 71, false),
        (8, 65, false),
        (11, 64, false),
        (9, 63, true),
        (9, 5, true),
        (9, 0xff, true),
        (3, 64, true),
        (7, 71, true),
        (0, 5, true),
    ] {
        let (cell, d0) = run_track_type_store(m, dev, first, track, byte);
        let expected = if stored { byte } else { 0xee };
        assert_eq!(cell, expected, "track {track} byte {byte:#x}");
        assert_eq!(d0, track, "the firmware continues with the track number");
    }
}
