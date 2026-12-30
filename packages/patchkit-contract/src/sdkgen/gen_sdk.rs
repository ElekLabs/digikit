//! `runtime/core/sdk/src/gen_sdk.rs` and the files of `gen_sdk/`: one file for each concept of `sdk/decl` that the runtime's SDK crate holds, in the folder of
//! its surface (`surface.rs`): `gen_sdk/shared/` for what serves none, `gen_sdk/<surface>/` for the imports of a provider, the sample pool and the settings.
//! The barrel holds the `mod` lines (each with the `path` of its file, so a module keeps its name `gen_sdk::<concept>`) and the exports only.

mod api;
mod optional;

use super::surface::{self, SHARED};
use super::*;

/// The barrel, relative to the repository root.
const BARREL: &str = "runtime/core/sdk/src/gen_sdk.rs";

/// One generated file of the folder of `surface`: the header comment, the module doc (`//!`, when there is one) and the body.
fn file(surface: &str, name: &str, doc: &str, body: String) -> (String, String) {
    let mut s = format!("// {HEADER}\n\n");
    if !doc.is_empty() {
        let _ = writeln!(s, "//! {doc}\n");
    }
    s.push_str(&body);
    (format!("{}/{name}.rs", surface::rust_dir(surface)), s)
}

/// The generated Rust files of the SDK crate: the barrel `gen_sdk.rs` and one file for each concept (path relative to the repository root, text).
pub(super) fn files(sdk: &Sdk) -> Result<Vec<(String, String)>> {
    let mut out = vec![
        file(SHARED, "runtime_version", "", runtime_version(sdk)),
        file(SHARED, "logk", "", logk(sdk)),
        file(
            SHARED,
            "limits",
            "Format and table limits (`[limits.max]` and `DK_PAGE_KNOBS`): array sizes of the runtime.",
            limits(sdk),
        ),
        file(
            SHARED,
            "rows",
            "The row templates of a module parameter (`DK_ROW_*` of `[page] consts`): the role of a parameter, and the number of roles.",
            rows(sdk),
        ),
        file(
            SHARED,
            "records",
            "The record kinds of the `register` section and the resources of `uses` (`[records]`).",
            records_consts(sdk, ""),
        ),
        file(
            SHARED,
            "keys",
            "The logical keys (`[keys] order`), numbered as `dk_key` of <dk/shared/keys.h> is: `NONE` is 0, the names follow from 1.",
            keys(sdk),
        ),
        file(
            "input",
            "input",
            "The input events a module gets (`[input]`): kinds, flag bits, the level encoder's control and the numbers of the view pool; the names of <dk/input/gen/input_consts.h> without `DK_`.",
            input(sdk),
        ),
        file(
            "ui",
            "knob_box",
            "The stock knob box in a parameter cell (`[knob_box]`): the names of <dk/ui/gen/knob_box.h> without `DK_`.",
            knob_box(sdk),
        ),
        file(
            "ui",
            "focus",
            "The numbers of `dk_focus` (`[focus]`): the names of <dk/ui/gen/focus_consts.h> without `DK_`.",
            focus(sdk),
        ),
        file(
            "sample",
            "sample_pool",
            "The sample pool layout (`[sample]`): entries, word offsets of an entry and of a control set.",
            sample_pool(sdk),
        ),
        file(
            SHARED,
            "declaration",
            "The declaration tables a content module exports (`[limits.module_declaration]`): the layout of each entry, the text lengths and the flags.",
            declaration(sdk),
        ),
        file(
            "shortcuts",
            "shortcuts",
            "The shortcut tables a content module exports (`[limits.module_shortcuts]`): the layout of a `dk_action_def` and a `dk_binding_def`, the limits of one module, the action kinds and the binding sources.",
            shortcuts(sdk),
        ),
        file(
            "ui",
            "menu_row",
            "The `dk_menu_row_def` a file exports for its DIGIKIT menu row (`[limits.module_menu_row]`): the layout.",
            menu_row(sdk),
        ),
        file(
            "settings",
            "settings",
            "The settings record (`[settings]`): the area of one copy, the key and value limits and the keys by owner.",
            settings(sdk),
        ),
        file(SHARED, "proto", "", proto_consts(sdk, "", "i32")),
        file(SHARED, "load", "", load(sdk)),
        file(SHARED, "optional", "", optional::source(sdk)?),
    ];
    out.extend(api::files(sdk)?);
    out.push((BARREL.to_string(), barrel()));
    Ok(out)
}

/// The barrel: a module for each file, named as the concept (`gen_sdk::keys`), loaded from the folder of its surface.
fn barrel() -> String {
    let mut s = format!("// {HEADER}\n\n");
    for (vis, name, surface, file) in [
        ("pub ", "api", SHARED, "api"),
        ("pub ", "declaration", SHARED, "declaration"),
        ("pub ", "focus", "ui", "focus"),
        ("pub ", "keys", SHARED, "keys"),
        ("pub ", "knob_box", "ui", "knob_box"),
        ("pub ", "limits", SHARED, "limits"),
        ("pub ", "load", SHARED, "load"),
        ("pub ", "input", "input", "input"),
        ("pub ", "logk", SHARED, "logk"),
        ("pub ", "menu_row_consts", "ui", "menu_row"),
        ("", "optional", SHARED, "optional"),
        ("pub ", "proto", SHARED, "proto"),
        ("pub ", "records", SHARED, "records"),
        ("pub ", "rows", SHARED, "rows"),
        ("", "runtime_version", SHARED, "runtime_version"),
        ("pub ", "sample_pool", "sample", "sample_pool"),
        ("pub ", "service_versions", SHARED, "service_versions"),
        ("pub ", "settings", "settings", "settings"),
        ("pub ", "shortcuts", "shortcuts", "shortcuts"),
    ] {
        let _ = writeln!(
            s,
            "#[path = \"gen_sdk/{surface}/{file}.rs\"]\n{vis}mod {name};"
        );
    }
    s.push_str("\npub use optional::OPTIONAL_COUNT;\npub use runtime_version::{CORE_REVISION, RUNTIME_VERSION};\n");
    s
}

/// The version of the runtime's contract (`[runtime] version`).
fn runtime_version(sdk: &Sdk) -> String {
    let rv = runtime_parts(sdk).expect("parse checked the runtime version");
    format!(
        "// {}.{}.{}\npub const RUNTIME_VERSION: u32 = {:#08x};\n/// The core revision (`[flash.DEVICE]` of runtime.toml).\npub const CORE_REVISION: u32 = {};\n",
        rv.0,
        rv.1,
        rv.2,
        pack_runtime(rv),
        crate::flash_floor::core_revision(&sdk.flash)
    )
}

/// The log kinds, flags and levels (`[log]`).
fn logk(sdk: &Sdk) -> String {
    let mut s = String::new();
    for k in &sdk.log.kind {
        let _ = writeln!(s, "pub const {}: u16 = {};", k.name, k.id);
    }
    let mut consts: Vec<(&String, &u32)> = sdk.log.consts.iter().collect();
    consts.sort_by_key(|(n, v)| (**v, (*n).clone()));
    for (n, v) in consts {
        let _ = writeln!(s, "pub const {n}: u32 = {v};");
    }
    let l = &sdk.log;
    for (n, v) in [
        ("F_ERROR", l.f_error),
        ("F_KEEP", l.f_keep),
        ("LEVEL_SHIFT", l.level_shift),
        ("LEVEL_MASK", l.level_mask),
        ("SOURCE_SHIFT", l.source_shift),
        ("SOURCE_MASK", l.source_mask),
    ] {
        let _ = writeln!(s, "pub const {n}: u16 = {v};");
    }
    for (i, n) in LEVELS.iter().enumerate() {
        let _ = writeln!(s, "pub const L_{}: u16 = {i};", n.to_uppercase());
    }
    s
}

/// The array sizes of `[limits.max]` and `DK_PAGE_KNOBS`.
fn limits(sdk: &Sdk) -> String {
    let m = &sdk.limits.max;
    let mut s = String::new();
    for (n, v) in [
        ("MAP_N", m.map_entries),
        ("MACHINE_TYPES", m.machine_types),
        ("MACHINE_PAGES", m.machine_pages),
        ("SHORTCUT_BINDINGS", m.shortcut_bindings),
        ("SHORTCUT_ACTIONS", m.shortcut_actions),
        ("LFO_WAVES", m.lfo_waves),
        ("MACHINE_ROWS", m.machine_rows),
        ("PARAM_ROWS", m.param_rows),
        ("PAGE_ROWS", m.page_rows),
        ("STAGE_BYTES", m.stage_bytes),
    ] {
        let _ = writeln!(s, "pub const {n}: usize = {v};");
    }
    let _ = writeln!(s, "pub const PAGE_KNOBS: usize = {};", page_knobs_of(sdk));
    s
}

/// The row templates (`DK_ROW_*`, numbered from 0 in the order of the declaration) and their count, the one owner of the role limit: the machines service's feel table
/// asserts its length against `ROW_COUNT`, and a parameter record's role is checked against it.
fn rows(sdk: &Sdk) -> String {
    let mut s = String::new();
    let mut count = 0;
    for c in &sdk.page.consts {
        let Some(name) = c.name.strip_prefix("DK_ROW_") else {
            continue;
        };
        assert_eq!(
            c.value, count,
            "the DK_ROW_* values are 0, 1, 2 ... in order"
        );
        let _ = writeln!(s, "pub const ROW_{name}: u32 = {};", c.value);
        count += 1;
    }
    let _ = writeln!(
        s,
        "/// The number of row templates: roles are `0 .. ROW_COUNT`."
    );
    let _ = writeln!(s, "pub const ROW_COUNT: usize = {count};");
    s
}

/// The logical key numbers (`[keys] order`).
fn keys(sdk: &Sdk) -> String {
    let mut s = String::from("pub const NONE: u32 = 0;\n");
    for (i, n) in sdk.keys.order.iter().enumerate() {
        let _ = writeln!(s, "pub const {n}: u32 = {};", i + 1);
    }
    for (doc, name, n) in [
        ("The number of the last logical key.", "COUNT", sdk.keys.order.len()),
        ("The number of key groups (`DK_KEYGROUP_*`).", "GROUPS", sdk.keys.groups.len()),
    ] {
        let _ = writeln!(s, "/// {doc}\npub const {name}: u32 = {n};");
    }
    s
}

/// The input event constants (`[input] consts`), named as in the C header without the `DK_` prefix.
fn input(sdk: &Sdk) -> String {
    let mut s = String::new();
    for c in &sdk.input.consts {
        let name = c
            .name
            .strip_prefix("DK_")
            .expect("an [input] name starts with DK_");
        if let Some(d) = &c.doc {
            let _ = writeln!(s, "/// {d}");
        }
        let _ = writeln!(s, "pub const {name}: u32 = {};", c.value);
    }
    s
}

/// The stock knob box (`[knob_box]`), as `i32` pixel counts.
fn knob_box(sdk: &Sdk) -> String {
    let mut s = String::new();
    for c in &sdk.knob_box.consts {
        let name = c
            .name
            .strip_prefix("DK_")
            .expect("a [knob_box] name starts with DK_");
        if let Some(d) = &c.doc {
            let _ = writeln!(s, "/// {d}");
        }
        let _ = writeln!(s, "pub const {name}: i32 = {};", c.value);
    }
    s
}

/// The numbers of `dk_focus` (`[focus]`): `u32`, and `i32` for one below 0.
fn focus(sdk: &Sdk) -> String {
    let mut s = String::new();
    let f = &sdk.focus;
    for c in f.consts.iter().chain(&f.kinds).chain(&f.actions) {
        let name = c
            .name
            .strip_prefix("DK_")
            .expect("a [focus] name starts with DK_");
        let ty = if c.value < 0 { "i32" } else { "u32" };
        let _ = writeln!(s, "/// {}", c.doc);
        let _ = writeln!(s, "pub const {name}: {ty} = {};", c.value);
    }
    s
}

/// The sample pool layout (`[sample]`): word offsets of `dk_sample_pool_entry` and of one control set.
fn sample_pool(sdk: &Sdk) -> String {
    let m = &sdk.sample;
    let mut s = String::new();
    let _ = writeln!(s, "pub const ENTRIES: usize = {};", m.pool_entries);
    let _ = writeln!(s, "pub const ENTRY_WORDS: usize = {};", m.pool_entry.len());
    for (i, f) in m.pool_entry.iter().enumerate() {
        let _ = writeln!(s, "pub const W_{}: usize = {i};", f.to_uppercase());
    }
    for (i, f) in m.pool_ctl.iter().enumerate() {
        let _ = writeln!(s, "pub const CTL_{}: usize = {i};", f.to_uppercase());
    }
    let _ = writeln!(s, "pub const CTL_WORDS: usize = {};", m.pool_ctl_words);
    s
}

/// The settings record's constants (`[settings]`).
fn settings(sdk: &Sdk) -> String {
    let st = &sdk.settings;
    let mut s = String::new();
    let _ = writeln!(s, "pub const SECTORS: u32 = {};", st.sectors);
    let _ = writeln!(s, "pub const COPIES: u32 = {};", st.copies);
    let _ = writeln!(s, "pub const KEY_MAX: usize = {};", st.key_max);
    let _ = writeln!(s, "pub const VALUE_MAX: usize = {};", st.value_max);
    s.push_str("/// (prefix, how a host reader decodes the value)\n");
    let _ = writeln!(s, "pub const KEYS: [(&str, &str); {}] = [", st.key.len());
    for k in &st.key {
        let _ = writeln!(s, "    ({:?}, {:?}),", k.prefix, k.value);
    }
    s.push_str("];\n");
    s
}

/// The load result codes and module states (`[load]`).
fn load(sdk: &Sdk) -> String {
    let mut s = String::new();
    for (n, st) in by_code(&sdk.load.status) {
        let _ = writeln!(s, "pub const {n}: i32 = {};", st.code);
    }
    for (n, st) in by_value(&states_of(sdk)) {
        let _ = writeln!(s, "pub const STATE_{n}: u8 = {st};");
    }
    s
}

/// The declaration tables' layout (`[limits.module_declaration]`): every value as a `u32`.
fn declaration(sdk: &Sdk) -> String {
    let mut s = String::new();
    for (n, v) in &sdk.limits.module_declaration {
        let _ = writeln!(s, "pub const {}: u32 = {v};", n.to_uppercase());
    }
    // the values a declaration's fields take (`[page] consts`: DK_ROW_*, DK_ROLE_*, the displays, DK_ROUTE_*), without the DK_
    for c in &sdk.page.consts {
        let name = c.name.strip_prefix("DK_").unwrap_or(&c.name);
        let _ = writeln!(s, "pub const {name}: u32 = {};", c.value);
    }
    s
}

/// The menu row's layout (`[limits.module_menu_row]`): `u32` byte offsets.
fn menu_row(sdk: &Sdk) -> String {
    let mut s = String::new();
    for (n, v) in menu_row_limits(sdk) {
        let _ = writeln!(s, "pub const {n}: u32 = {v};");
    }
    s
}

/// The shortcut tables' layout and limits (`[limits.module_shortcuts]`): `u32` byte offsets and counts, the label size and the action kinds.
fn shortcuts(sdk: &Sdk) -> String {
    let m = &sdk.limits.module_shortcuts;
    let mut s = String::new();
    for (n, v) in shortcut_limits(sdk).into_iter().filter(|(n, _)| {
        *n != "ACTION_LABEL_BYTES"
            && !n.starts_with("ACTION_KIND_")
            && !n.starts_with("BINDING_SOURCE_")
    }) {
        let _ = writeln!(s, "pub const {n}: u32 = {v};");
    }
    let _ = writeln!(
        s,
        "/// Bytes of an action's label field: 1 to 23 characters and the NUL."
    );
    let _ = writeln!(
        s,
        "pub const ACTION_LABEL_BYTES: usize = {};",
        m.action_label_bytes
    );
    s.push_str("/// What an action does: it fires (`on`, `off`). A value goes through a parameter (docs/plans/extensible-architecture.md 4.4).\npub mod action_kind {\n");
    let _ = writeln!(s, "    pub const TRIGGER: u16 = {};", m.action_kind_trigger);
    s.push_str("}\n");
    s.push_str("/// What a binding's source is: the one kind byte of `dk_binding_def`; the four bytes of the source mean what the kind says.\npub mod binding_source {\n");
    let _ = writeln!(s, "    pub const KEY: u8 = {};", m.binding_source_key);
    let _ = writeln!(s, "    pub const CC: u8 = {};", m.binding_source_cc);
    let _ = writeln!(s, "    pub const NRPN: u8 = {};", m.binding_source_nrpn);
    let _ = writeln!(s, "    pub const NOTE: u8 = {};", m.binding_source_note);
    s.push_str("}\n");
    s
}
