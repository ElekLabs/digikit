//! The fixture library of patchkit's tests: modules built in memory from a manifest text and an inline object, never scanned from
//! the repository and never built with a toolchain. A test states the modules its behaviour needs and `library` holds exactly those.

use patchkit::module::{Library, Module};
use serde_json::json;

/// The library of `modules` and the installer patchkit adds by itself whenever a module places an object in `cf.expansion`.
pub fn library(modules: Vec<Module>) -> Library {
    let mut all = vec![expansion()];
    all.extend(modules);
    Library { modules: all }
}

/// `core/expansion` in miniature: the same manifest shape (the loader hook at the reset path, the externs to the segment chain and the
/// stock helpers) over a 20-byte stand-in for the loader, which the tests never run.
pub fn expansion() -> Module {
    let text = r#"[module]
id = "core/expansion"
version = "0.1.0"
name = "Expansion memory"
category = "core"
role = "installer"
type = "framework"
author = "digikit"
status = "experimental"
summary = "fixture installer"
requires = []
conflicts = []

[targets]
"dt2-1.17" = "experimental"
"dn2-1.12" = "experimental"

[[object]]
path = "build/loader.dko.json"
place = "cf.flash_cave"

[object.externs]
pk_segs = "pk.segments"
pk_copy_helper = "cf.rtos.value.reset.copy_helper"
pk_clear_helper = "cf.rtos.value.reset.clear_helper"

[[op]]
op = "write"
anchor = "cf.rtos.fn.reset.init_calls"
hex = "4eb9000000004e71"

[[op.reloc]]
offset = 2
type = "cf.32"
symbol = "pk_loader"

[[claim]]
resource = "cf.rtos.fn.reset.init_calls"
"#;
    let obj = json!({
        "format": 1, "arch": "cf", "source_sha256": "0".repeat(64),
        "sections": [{"name": ".text", "kind": "text", "align": 2, "size": 20,
            "hex": "41f9000000004eb9000000004eb900000000".to_string() + "4e75"}],
        "symbols": [
            {"name": "pk_loader", "section": ".text", "value": 0, "global": true},
            {"name": "pk_segs", "section": null, "value": 0, "global": true},
            {"name": "pk_copy_helper", "section": null, "value": 0, "global": true},
            {"name": "pk_clear_helper", "section": null, "value": 0, "global": true}
        ],
        "relocs": [
            {"section": ".text", "offset": 2, "type": "cf.32", "symbol": "pk_segs", "addend": 0},
            {"section": ".text", "offset": 8, "type": "cf.32", "symbol": "pk_copy_helper", "addend": 0},
            {"section": ".text", "offset": 14, "type": "cf.32", "symbol": "pk_clear_helper", "addend": 0}
        ]
    });
    let read = move |_p: &str| -> patchkit::Result<String> { Ok(obj.to_string()) };
    Module::from_parts(text, &read).unwrap()
}

/// A module of the standard test header followed by `body`; `dko` is the object every `[[object]]` of it reads.
pub fn try_module(
    id: &str,
    header_extra: &str,
    body: &str,
    dko: Option<serde_json::Value>,
) -> patchkit::Result<Module> {
    let text = format!(
        "[module]\nid = \"{id}\"\nversion = \"1.0.0\"\nname = \"{id}\"\ncategory = \"test\"\ntype = \"raw\"\nauthor = \"digikit\"\nstatus = \"experimental\"\nsummary = \"synthetic\"\n{header_extra}\n{body}\n"
    );
    let read = move |_p: &str| -> patchkit::Result<String> { Ok(dko.clone().unwrap().to_string()) };
    Module::from_parts(&text, &read)
}

pub fn module(id: &str, header_extra: &str, body: &str, dko: Option<serde_json::Value>) -> Module {
    try_module(id, header_extra, body, dko).unwrap()
}

/// A ColdFire object with `rts; rts` in .text and the global symbols `_f` (0) and `_g` (2).
pub fn cf_obj() -> serde_json::Value {
    json!({
        "format": 1, "arch": "cf", "source_sha256": "0".repeat(64),
        "sections": [{"name": ".text", "kind": "text", "align": 2, "size": 4, "hex": "4e754e75"}],
        "symbols": [
            {"name": "_f", "section": ".text", "value": 0, "global": true},
            {"name": "_g", "section": ".text", "value": 2, "global": true}
        ],
        "relocs": []
    })
}

/// The core modules of the repository (`runtime/`, `services/`) with their committed objects, none built, for a test of a core module's
/// own facts (`core/rows`, `core/runtime`, ...). It never reads the content roots, so no content module can fail it; whether the
/// objects are current is the objects check's job. A test of patchkit's behaviour states its modules with `library` instead.
#[allow(dead_code)]
pub fn committed_repo() -> Library {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut lib = Library::default();
    for dir in ["runtime", "services"] {
        lib.extend_unique(Library::scan(&root.join(dir)).unwrap().modules)
            .unwrap();
    }
    lib
}

/// A ColdFire object `patchkit pack` accepts: code, a `dk_module` record whose `init` is the first function, and one runtime import (so the file needs the runtime's MINOR).
#[allow(dead_code)]
pub fn packable_obj() -> serde_json::Value {
    json!({
        "format": 1, "arch": "cf", "source_sha256": "0".repeat(64),
        "sections": [
            {"name": ".text", "kind": "text", "align": 2, "size": 4, "hex": "4e754e75"},
            {"name": ".data", "kind": "data", "align": 4, "size": 20, "hex": "0000000000000000000000000000000000000000"}
        ],
        "symbols": [
            {"name": "_f", "section": ".text", "value": 0, "global": true},
            {"name": "dk_module", "section": ".data", "value": 0, "global": true},
            {"name": "dk_ui_menu_new", "section": null, "value": 0, "global": true}
        ],
        "relocs": [
            {"section": ".data", "offset": 0, "type": "cf.32", "symbol": "_f", "addend": 0},
            {"section": ".data", "offset": 16, "type": "cf.32", "symbol": "dk_ui_menu_new", "addend": 0}
        ]
    })
}
