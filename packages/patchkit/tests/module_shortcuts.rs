//! A real packed module read back through the header: the tables a module declares reach its `EXPORTS` entry and read back through them, and the key bindings (and
//! only they) put a hard need on the shortcuts service. Most cases use a fixture object built here; `a_compiled_module_...` packs `test/action-tables`, built by the ColdFire compiler.

use dkheader::{PackageHeader, name_hash};
use patchkit::dkm::{self, Dkm};
use patchkit::dko::{Dko, DkoReloc, DkoSection, DkoSymbol, FORMAT};
use patchkit::error::hex;
use patchkit::key_binding_stock::BindingKeys;
use patchkit::module_shortcuts::{ModuleShortcuts, Source, TableSizes};

const RODATA: &[u8] = b"mantra\0Mantra page\0density\0Density\0nope\0";

/// The bytes of `.text` in the fixture: they come first in the image, so an export's image offset is its `.data` offset plus this.
const TEXT_BYTES: u32 = 8;

fn word(v: &mut Vec<u8>, w: u32) {
    v.extend_from_slice(&w.to_be_bytes());
}

fn section(name: &str, kind: &str, bytes: &[u8]) -> DkoSection {
    DkoSection {
        name: name.into(),
        kind: kind.into(),
        align: 4,
        size: bytes.len() as u32,
        hex: hex(bytes),
    }
}

fn sym(name: &str, section: &str, value: u64) -> DkoSymbol {
    DkoSymbol {
        name: name.into(),
        section: Some(section.into()),
        value,
        global: true,
        size: 0,
    }
}

/// A table symbol, with the byte size a compiler records.
fn table(name: &str, value: u64, size: u64) -> DkoSymbol {
    DkoSymbol {
        size,
        ..sym(name, ".data", value)
    }
}

fn rel(offset: u64, symbol: &str, addend: i64) -> DkoReloc {
    DkoReloc {
        section: ".data".into(),
        offset,
        rtype: "cf.32".into(),
        symbol: symbol.into(),
        addend,
    }
}

/// `dk_module` (init only), two actions, and one key binding for each `(hold, press)` of `keys`, of the action named at `rodata` offset `action`.
fn object(keys: &[(u16, u16)], action: i64) -> Dko {
    object_with(keys, action, false)
}

/// [`object`], and when `import` a word that points at the import `dk_shortcuts_open` (the module then has a hard need of the shortcuts service).
fn object_with(keys: &[(u16, u16)], action: i64, import: bool) -> Dko {
    let mut d = vec![];
    for w in [0u32, 0, 0, 0] {
        word(&mut d, w); // dk_module at 0
    }
    // actions[0] at 16 and actions[1] at 56: triggers
    for w in [40u32, 0, 0, 1, 0, 0, 0, 0, 0, 0] {
        word(&mut d, w);
    }
    for w in [40u32, 0, 0, 1, 0, 0, 0, 0, 0, 0] {
        word(&mut d, w);
    }
    word(&mut d, 2); // count at 96
    let mut relocs = vec![
        rel(0, "init_fn", 0),
        rel(20, "ro", 0),
        rel(24, "ro", 7),
        rel(40, "on_fn", 0),
        rel(60, "ro", 19),
        rel(64, "ro", 27),
        rel(80, "on_fn", 0),
    ];
    let mut symbols = vec![
        sym("init_fn", ".text", 0),
        sym("on_fn", ".text", 2),
        sym("ro", ".rodata", 0),
        sym("dk_module", ".data", 0),
        table("dk_module_actions", 16, 80),
        sym("dk_module_actions_count", ".data", 96),
    ];
    if !keys.is_empty() {
        let first = d.len() as u64; // the key bindings at 100
        for (i, (hold, press)) in keys.iter().enumerate() {
            word(&mut d, 16);
            word(&mut d, 0); // target
            word(&mut d, 1 << 24); // source: a key
            d.extend_from_slice(&hold.to_be_bytes());
            d.extend_from_slice(&press.to_be_bytes());
            relocs.push(rel(first + 16 * i as u64 + 4, "ro", action));
        }
        word(&mut d, keys.len() as u32);
        symbols.push(table("dk_module_bindings", first, 16 * keys.len() as u64));
        symbols.push(sym(
            "dk_module_bindings_count",
            ".data",
            first + 16 * keys.len() as u64,
        ));
    }
    if import {
        relocs.push(rel(d.len() as u64, "dk_shortcuts_open", 0));
        word(&mut d, 0);
    }
    let mut o = Dko {
        format: FORMAT,
        arch: "cf".into(),
        toolchain: Default::default(),
        sections: vec![
            section(
                ".text",
                "text",
                &[0x4e, 0x75].repeat(TEXT_BYTES as usize / 2),
            ),
            section(".rodata", "rodata", RODATA),
            section(".data", "data", &d),
        ],
        symbols,
        relocs,
    };
    o.stamp_isa();
    o
}

fn opts() -> dkm::Options {
    dkm::Options {
        name: "test/x".into(),
        version: 0x010203,
        trace: false,
        stereo: false,
        gate: false,
        service: None,
        payloads: vec![],
        identity: None,
        display_name: None,
    }
}

fn header(file: &[u8]) -> PackageHeader<'static> {
    // the table bytes outlive the test: leaked, as the header borrows them
    let register = Dkm::parse(file).unwrap().register;
    PackageHeader::parse(Box::leak(register.into_boxed_slice())).unwrap()
}

/// The tables of a packed module, read the way the pack reads them: through the exports of its header and its image.
fn read_shortcuts(file: &[u8]) -> ModuleShortcuts {
    let dkm = Dkm::parse(file).unwrap();
    let exports: Vec<_> = header(file).exports().collect();
    let symbol = |name: &str| Ok(exports.iter().find(|p| p.a == name_hash(name)).map(|p| p.b));
    ModuleShortcuts::extract(&dkm.image, &dkm.reloc_words(), &symbol, TableSizes::Packed).unwrap()
}

#[test]
fn a_packed_module_lists_its_actions_and_key_bindings_and_needs_the_input_service() {
    let file = dkm::pack(&object(&[(16, 22)], 0), &opts()).unwrap();
    let h = header(&file);
    let t = read_shortcuts(&file);
    assert_eq!(
        t.actions().iter().map(|a| a.label()).collect::<Vec<_>>(),
        ["Mantra page", "Density"]
    );
    let b = &t.bindings()[0];
    assert_eq!((b.target(), b.keys()), ("mantra", Some((16, 22))));
    let need = h
        .needs()
        .find(|n| n.service == name_hash("shortcuts"))
        .unwrap();
    assert!(need.hard);
    // the check reads the same binding from the packed file, named by its action's label
    let bindings = BindingKeys::of_file(&file).unwrap();
    assert_eq!(
        (bindings[0].name(), bindings[0].hold(), bindings[0].press()),
        ("Mantra page", 16, 22)
    );
}

#[test]
fn a_packed_module_exports_its_tables_by_name_hash_with_no_flag_bits() {
    let exports = |keys: &[(u16, u16)]| -> Vec<(u32, u32)> {
        let file = dkm::pack(&object(keys, 0), &opts()).unwrap();
        let mut e: Vec<_> = header(&file).exports().map(|p| (p.a, p.b)).collect();
        e.sort();
        e
    };
    let sorted = |mut v: Vec<(u32, u32)>| {
        v.sort();
        v
    };
    assert_eq!(
        exports(&[(16, 22)]),
        sorted(vec![
            (name_hash("dk_module_actions"), TEXT_BYTES + 16),
            (name_hash("dk_module_actions_count"), TEXT_BYTES + 96),
            (name_hash("dk_module_bindings"), TEXT_BYTES + 100),
            (name_hash("dk_module_bindings_count"), TEXT_BYTES + 116),
        ])
    );
    assert_eq!(
        exports(&[]),
        sorted(vec![
            (name_hash("dk_module_actions"), TEXT_BYTES + 16),
            (name_hash("dk_module_actions_count"), TEXT_BYTES + 96),
        ])
    );
}

#[test]
fn a_module_with_exports_declares_the_exports_floor_and_one_without_declares_none() {
    // header word 0x30: the runtime the file needs (bit 31 is the trace flag); the fixture links no runtime import, so only the exports can give it a floor
    let needed = |o: &Dko| {
        let file = dkm::pack(o, &opts()).unwrap();
        u32::from_be_bytes(file[0x30..0x34].try_into().unwrap()) & !(1 << 31)
    };
    // the floor is a version the current runtime loads (its own rule), and a real one: 0 would let an older runtime take a module that reads exports it lacks
    let floor = needed(&object(&[(16, 22)], 0));
    assert!(dkrt_abi::runtime_state::runtime_accepts(floor));
    // default bindings need the runtime that reads them; actions alone only one that accepts exports
    assert_eq!(floor, patchkit::sdkgen::module_bindings_runtime());
    assert_eq!(
        needed(&object(&[], 0)),
        patchkit::sdkgen::module_exports_runtime()
    );
    let mut none = object(&[], 0);
    none.symbols
        .retain(|s| !s.name.starts_with("dk_module_actions"));
    none.stamp_isa();
    assert_eq!(needed(&none), 0);
}

#[test]
fn a_module_with_actions_only_has_no_need_on_the_input_service() {
    let file = dkm::pack(&object(&[], 0), &opts()).unwrap();
    let h = header(&file);
    let t = read_shortcuts(&file);
    assert_eq!((t.actions().len(), t.bindings().len()), (2, 0));
    assert!(h.needs().all(|n| n.service != name_hash("shortcuts")));
}

#[test]
fn a_binding_of_an_action_the_module_does_not_declare_stops_the_pack() {
    // rodata offset 35 is "nope"
    let e = dkm::pack(&object(&[(16, 22)], 35), &opts()).unwrap_err();
    assert!(e.0.contains("names action \"nope\""), "{}", e.0);
}

#[test]
fn a_count_that_is_not_the_size_of_its_table_stops_the_pack() {
    let mut o = object(&[(16, 22)], 0);
    // the object file says the table is three entries of 40 bytes while the count says two
    for s in &mut o.symbols {
        if s.name == "dk_module_actions" {
            s.size = 120;
        }
    }
    let e = dkm::pack(&o, &opts()).unwrap_err();
    assert!(
        e.0.contains("sizeof dk_module_actions / sizeof dk_module_actions[0]"),
        "{}",
        e.0
    );
    // and the size the count gives is accepted
    for s in &mut o.symbols {
        if s.name == "dk_module_actions" {
            s.size = 80;
        }
    }
    assert!(dkm::pack(&o, &opts()).is_ok());
}

#[test]
fn a_hard_need_of_the_input_service_stays_the_one_entry_when_key_bindings_add_theirs() {
    let file = dkm::pack(&object_with(&[(16, 22)], 0, true), &opts()).unwrap();
    let needs: Vec<_> = header(&file)
        .needs()
        .filter(|n| n.service == name_hash("shortcuts"))
        .collect();
    assert_eq!(needs.len(), 1, "{needs:?}");
    assert!(needs[0].hard);
}

/// The fixture `test/action-tables`, compiled by the ColdFire toolchain and packed (skipped when it is not installed): the structs are read at the offsets the compiler gave them.
#[test]
fn a_compiled_module_has_its_tables_read_at_the_offsets_the_compiler_gave_them() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    if !patchkit::build::toolchain::Env::new(&root).m68k_or_skip() {
        return;
    }
    let out = std::env::temp_dir().join(format!("pk-action-tables-{}.dkm", std::process::id()));
    let r = std::process::Command::new(env!("CARGO_BIN_EXE_patchkit"))
        .arg("--root")
        .arg(&root)
        .args(["pack", "test/action-tables", "--device", "dt2", "-o"])
        .arg(&out)
        .output()
        .unwrap();
    assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    let file = std::fs::read(&out).unwrap();
    let _ = std::fs::remove_file(&out);
    let h = header(&file);
    let t = read_shortcuts(&file);
    let actions = t.actions();
    assert_eq!(
        actions
            .iter()
            .map(|a| (a.id(), a.label()))
            .collect::<Vec<_>>(),
        [("page", "Test page"), ("density", "Density")]
    );
    assert_eq!(
        actions[1].at() - actions[0].at(),
        dkrt_sdk::shortcuts::ACTION_DEF_BYTES,
        "the stride is sizeof(dk_action_def)"
    );
    let bindings: Vec<_> = t
        .bindings()
        .iter()
        .map(|b| (b.target(), b.source()))
        .collect();
    assert_eq!(
        bindings,
        [
            (
                "page",
                Source::Key {
                    hold: 16,
                    press: 22
                }
            ),
            (
                "page",
                Source::Key {
                    hold: 17,
                    press: 0x100 + 1
                }
            ),
            ("density", Source::Cc(20)),
        ]
    );
    assert!(
        h.needs()
            .any(|n| n.service == name_hash("shortcuts") && n.hard)
    );
}

/// A library of the module `test/keys` (for every runtime device) whose one object is `dko`: what `pack_module` takes, as the browser's packer builds it.
fn library(dko: &Dko) -> patchkit::module::Library {
    let manifest = "[module]\nid = \"test/keys\"\nversion = \"0.1.0\"\nname = \"Keys\"\ncategory = \"test\"\ntype = \"raw\"\nauthor = \"digikit\"\nstatus = \"experimental\"\nsummary = \"s\"\n[[object]]\npath = \"keys.dko.json\"\nplace = \"cf.expansion\"\n";
    // the object file format has the section kinds text, data and bss: the read-only data is data
    let mut file = dko.clone();
    for section in &mut file.sections {
        if section.kind == "rodata" {
            section.kind = "data".into();
        }
    }
    file.stamp_isa();
    let json = serde_json::to_string(&file).unwrap();
    patchkit::module::Library {
        modules: vec![
            patchkit::module::Module::from_parts(manifest, &|path| match path.ends_with(".json") {
                true => Ok(json.clone()),
                false => Err(patchkit::error::Error(format!("no {path}"))),
            })
            .unwrap(),
        ],
    }
}

fn pack_keys(keys: &[(u16, u16)]) -> Result<Vec<u8>, String> {
    patchkit::pack::pack_module(
        &library(&object(keys, 0)),
        "test/keys",
        &patchkit::pack::PackOptions::default(),
    )
    .map(|p| p.bytes)
    .map_err(|e| e.0)
}

/// The rules run in `pack_module`, which every path that packs goes through (the CLI, the browser, a card build), not in the CLI alone.
#[test]
fn pack_module_refuses_two_bindings_of_a_module_that_take_the_same_keys() {
    assert!(pack_keys(&[(16, 22), (17, 22)]).is_ok());
    let e = pack_keys(&[(16, 22), (16, 22)]).unwrap_err();
    assert!(e.contains("overlapping keys under one hold key"), "{e}");
}

#[test]
fn pack_module_refuses_a_hold_key_inside_the_press_group() {
    let trig1 = patchkit::stock_keys::logical_key("TRIG 1").unwrap();
    let e = pack_keys(&[(u16::from(trig1), 0x101)]).unwrap_err();
    assert!(e.contains("inside the press range"), "{e}");
}
