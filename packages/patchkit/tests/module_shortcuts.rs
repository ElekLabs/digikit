//! A real packed module read back through the header: the actions and key bindings a module exports reach its `ACTIONS` and `KEY_BINDINGS` entries, and the key bindings (and
//! only they) put a soft need on the shortcuts service. Most cases use a fixture object built here; `a_compiled_module_...` packs `test/action-tables`, built by the ColdFire compiler.

use dkheader::{PackageHeader, ShortcutsTable, action_kind, name_hash};
use patchkit::dkm::{self, Dkm};
use patchkit::dko::{Dko, DkoReloc, DkoSection, DkoSymbol, FORMAT};
use patchkit::error::hex;
use patchkit::key_binding_stock::BindingKeys;

const RODATA: &[u8] = b"mantra\0Mantra page\0density\0Density\0nope\0";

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

/// `dk_module` (init only), two actions, and `bindings` key bindings of the action named at `rodata` offset `action`; the tables are exported when `export_bindings` is set.
fn object(bindings: u32, action: i64) -> Dko {
    object_with(bindings, action, false)
}

/// [`object`], and when `import` a word that points at the import `dk_shortcuts_open` (the module then has a hard need of the shortcuts service).
fn object_with(bindings: u32, action: i64, import: bool) -> Dko {
    let mut d = vec![];
    for w in [0u32, 0, 0, 0] {
        word(&mut d, w); // dk_module at 0
    }
    // actions[0] at 16: a trigger; actions[1] at 56: a value
    for w in [40u32, 0, 0, 1, 0, 0, 0, 0, 0, 0] {
        word(&mut d, w);
    }
    for w in [40u32, 0, 0, 2, 0, 32, 0, 0, 0, 0] {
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
        rel(88, "set_fn", 0),
    ];
    let mut symbols = vec![
        sym("init_fn", ".text", 0),
        sym("on_fn", ".text", 2),
        sym("set_fn", ".text", 4),
        sym("ro", ".rodata", 0),
        sym("dk_module", ".data", 0),
        sym("dk_module_actions", ".data", 16),
        sym("dk_module_actions_count", ".data", 96),
    ];
    if bindings > 0 {
        word(&mut d, 12); // key binding at 100
        word(&mut d, 0);
        d.extend_from_slice(&[0, 16, 0, 22]); // hold TRK, press PAGE
        word(&mut d, bindings); // count at 112
        relocs.push(rel(104, "ro", action));
        symbols.push(sym("dk_module_key_bindings", ".data", 100));
        symbols.push(sym("dk_module_key_bindings_count", ".data", 112));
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
                &[0x4e, 0x75, 0x4e, 0x75, 0x4e, 0x75, 0x4e, 0x75],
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
    }
}

fn header(file: &[u8]) -> PackageHeader<'static> {
    // the table bytes outlive the test: leaked, as the header borrows them
    let register = Dkm::parse(file).unwrap().register;
    PackageHeader::parse(Box::leak(register.into_boxed_slice())).unwrap()
}

#[test]
fn a_packed_module_lists_its_actions_and_key_bindings_and_needs_the_input_service_softly() {
    let file = dkm::pack(&object(1, 0), &opts()).unwrap();
    let h = header(&file);
    let t = ShortcutsTable::of(h);
    let actions: Vec<_> = t.actions().collect();
    assert_eq!(
        actions
            .iter()
            .map(|a| (a.label(), a.kind()))
            .collect::<Vec<_>>(),
        [
            ("Mantra page", action_kind::TRIGGER),
            ("Density", action_kind::VALUE)
        ]
    );
    let b = t.key_bindings().next().unwrap();
    assert_eq!(
        (b.action(), b.hold(), b.press()),
        (name_hash("mantra"), 16, 22)
    );
    let need = h
        .needs()
        .find(|n| n.service == name_hash("shortcuts"))
        .unwrap();
    assert!(!need.hard);
    // the check reads the same binding from the packed file, named by its action's label
    let bindings = BindingKeys::of_file(&file).unwrap();
    assert_eq!(
        (bindings[0].name(), bindings[0].hold(), bindings[0].press()),
        ("Mantra page", 16, 22)
    );
}

#[test]
fn a_module_with_actions_only_has_no_need_on_the_input_service() {
    let file = dkm::pack(&object(0, 0), &opts()).unwrap();
    let h = header(&file);
    assert_eq!(ShortcutsTable::of(h).actions().count(), 2);
    assert!(h.needs().all(|n| n.service != name_hash("shortcuts")));
}

#[test]
fn a_binding_of_an_action_the_module_does_not_declare_stops_the_pack() {
    // rodata offset 35 is "nope"
    let e = dkm::pack(&object(1, 35), &opts()).unwrap_err();
    assert!(e.0.contains("names action \"nope\""), "{}", e.0);
}

#[test]
fn a_hard_need_of_the_input_service_stays_the_one_entry_when_key_bindings_add_a_soft_one() {
    let file = dkm::pack(&object_with(1, 0, true), &opts()).unwrap();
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
    let t = ShortcutsTable::of(h);
    let actions: Vec<_> = t.actions().collect();
    assert_eq!(
        actions
            .iter()
            .map(|a| (a.id(), a.label(), a.kind(), a.min(), a.max()))
            .collect::<Vec<_>>(),
        [
            (name_hash("page"), "Test page", action_kind::TRIGGER, 0, 0),
            (name_hash("density"), "Density", action_kind::VALUE, -3, 32)
        ]
    );
    assert_eq!(
        actions[1].at() - actions[0].at(),
        dkheader::ACTION_DEF_BYTES,
        "the stride is sizeof(dk_action_def)"
    );
    let bindings: Vec<_> = t
        .key_bindings()
        .map(|b| (b.action(), b.hold(), b.press()))
        .collect();
    assert_eq!(
        bindings,
        [
            (name_hash("page"), 16, 22),
            (name_hash("page"), 17, 0x100 + 1)
        ]
    );
    assert!(
        h.needs()
            .any(|n| n.service == name_hash("shortcuts") && !n.hard)
    );
}
