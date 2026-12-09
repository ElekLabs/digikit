//! The protocol numbers of `[protocol]`, `[load]`, `[log]` and `[spans]`, written per message family for the three hosts: the Python package
//! `tools/device/dkproto/`, the Rust module `packages/dkupload/src/gen_proto/` and the TypeScript folder `packages/dk-session/src/gen_proto/`.
//! Each language has a barrel (`__init__.py`, `gen_proto.rs`, `gen_proto.ts`) that only re-exports the family files, so importers do not name a family.

use super::*;

/// The families of the Python package, in the order ruff sorts the barrel imports.
const PY_FAMILIES: [&str; 8] = [
    "caps", "commands", "limits", "pools", "ranges", "records", "settings", "status",
];
/// The families of the Rust module, in the order rustfmt sorts the `mod` and `pub use` lines.
const RS_FAMILIES: [&str; 6] = ["caps", "commands", "limits", "pools", "ranges", "status"];
/// The families of the TypeScript folder.
const TS_FAMILIES: [&str; 9] = [
    "limits", "services", "records", "commands", "status", "caps", "pools", "ranges", "log",
];

/// Every output of the protocol numbers: (path relative to the repository root, text), the family files and the barrels.
pub(super) fn files(sdk: &Sdk) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut barrel = format!("# {HEADER}\n\n");
    for f in PY_FAMILIES {
        out.push((
            format!("{PROTO_PY_DIR}/{f}.py"),
            format!("# {HEADER}\n\n{}\n", py_family(sdk, f).trim_end()),
        ));
        let _ = writeln!(
            barrel,
            "from tools.device.dkproto.{f} import *  # noqa: F403"
        );
    }
    out.push((format!("{PROTO_PY_DIR}/__init__.py"), barrel));
    let mut barrel = format!("// {HEADER}\n\n#![allow(unused_imports)]\n\n");
    for f in RS_FAMILIES {
        let _ = writeln!(barrel, "mod {f};");
    }
    barrel.push('\n');
    for f in RS_FAMILIES {
        let _ = writeln!(barrel, "pub use {f}::*;");
    }
    for f in RS_FAMILIES {
        out.push((
            format!("{PROTO_RS_DIR}/{f}.rs"),
            format!(
                "// {HEADER}\n\n#![allow(dead_code)]\n\n{}",
                rust_family(sdk, f, "", "i8")
            ),
        ));
    }
    out.push((format!("{PROTO_RS_DIR}.rs"), barrel));
    let mut barrel = format!("// {HEADER}\n\n");
    for f in TS_FAMILIES {
        out.push((
            format!("{PROTO_TS_DIR}/{f}.ts"),
            format!("// {HEADER}\n\n{}\n", ts_family(sdk, f).trim_end()),
        ));
        let _ = writeln!(barrel, "export * from './gen_proto/{f}.ts';");
    }
    out.push((format!("{PROTO_TS_DIR}.ts"), barrel));
    out
}

/// The protocol's Rust constants, one per line with `indent`; the statuses have type `status_ty`. The families in file order, with the
/// send slots between the core pools and the ranges (`gen_sdk.rs` takes the same text).
pub(super) fn proto_consts(sdk: &Sdk, indent: &str, status_ty: &str) -> String {
    let mut s = String::new();
    for f in ["limits", "commands", "status", "caps", "pools", "ranges"] {
        s.push_str(&rust_family(sdk, f, indent, status_ty));
    }
    s
}

/// One family of the Rust constants.
fn rust_family(sdk: &Sdk, family: &str, indent: &str, status_ty: &str) -> String {
    let p = &sdk.protocol;
    let mut s = String::new();
    match family {
        "limits" => {
            let _ = writeln!(s, "{indent}pub const VERSION: u8 = {};", p.version);
            for (n, v) in p.limits.all() {
                let _ = writeln!(s, "{indent}pub const {n}: usize = {v};");
            }
        }
        "commands" => {
            for (n, v) in by_value(&p.commands) {
                let _ = writeln!(s, "{indent}pub const CMD_{n}: u8 = {v:#04x};");
            }
            for (n, v) in by_value(&p.service) {
                let _ = writeln!(s, "{indent}pub const SVC_{n}: u8 = {v:#04x};");
            }
        }
        "status" => {
            for (n, st) in by_code(&p.status) {
                let _ = writeln!(s, "{indent}pub const {n}: {status_ty} = {};", st.code);
            }
        }
        "caps" => {
            for (n, bit) in by_value(&p.caps) {
                let _ = writeln!(s, "{indent}pub const CAP_{n}: u32 = 1 << {bit};");
            }
        }
        "pools" => {
            let _ = writeln!(
                s,
                "{indent}/// The core pools of `[[core_pool]]`, in file order: (`name_hash` of the pool name, `dkheader::limit_kind`, the 4 menu characters padded with spaces, or 4 zero bytes for none)."
            );
            let _ = writeln!(
                s,
                "{indent}pub const CORE_POOLS: [(u32, u8, [u8; 4]); {}] = [",
                sdk.core_pool.len()
            );
            for c in &sdk.core_pool {
                let kind = limit_kind_number(&c.limit_kind);
                let label = match &c.label {
                    None => [0u8; 4],
                    Some(l) => {
                        let mut t = [b' '; 4];
                        t[..l.len()].copy_from_slice(l.as_bytes());
                        t
                    }
                };
                let _ = writeln!(
                    s,
                    "{indent}    ({:#010x}, {kind}, {label:?}), // core.{}",
                    dkheader::name_hash(&c.name),
                    c.name
                );
            }
            let _ = writeln!(s, "{indent}];");
            for (i, c) in sdk.core_pool.iter().enumerate() {
                let _ = writeln!(
                    s,
                    "{indent}/// `CORE_POOLS[{i}]`: the pool `core.{}`.\n{indent}pub const CORE_POOL_{}: usize = {i};",
                    c.name,
                    c.name.to_uppercase()
                );
            }
            let _ = writeln!(
                s,
                "{indent}/// The most effects that run on a send bus (`[limits.max] send_slots`): the size of the send arrays of the fx service.\n{indent}pub const MAX_SEND_SLOTS: u32 = {};",
                sdk.limits.max.send_slots
            );
        }
        "ranges" => {
            let _ = writeln!(
                s,
                "{indent}/// The command ranges a module may register, as (first, last)."
            );
            let _ = writeln!(
                s,
                "{indent}pub const RANGES: [(u8, u8); {}] = [",
                p.ranges.len()
            );
            for (n, [first, last]) in &p.ranges {
                let _ = writeln!(s, "{indent}    ({first:#04x}, {last:#04x}), // {n}");
            }
            let _ = writeln!(s, "{indent}];");
            for (n, [first, last]) in &p.ranges {
                let _ = writeln!(
                    s,
                    "{indent}pub const RANGE_{}: (u8, u8) = ({first:#04x}, {last:#04x});",
                    n.to_uppercase()
                );
            }
        }
        _ => unreachable!("no Rust protocol family {family}"),
    }
    s
}

/// One family of the Python module.
fn py_family(sdk: &Sdk, family: &str) -> String {
    let p = &sdk.protocol;
    let mut s = String::new();
    match family {
        "limits" => {
            let _ = writeln!(s, "VERSION = {}", p.version);
            for (n, v) in p.limits.all() {
                let _ = writeln!(s, "{n} = {v}");
            }
            s.push_str("\n# the .dkm loader's format limits ([limits.format])\n");
            for (n, v) in format_limits(sdk) {
                let _ = writeln!(s, "{n} = {v}");
            }
            let _ = writeln!(s, "H_ROLE = {}", header_const(sdk, "H_ROLE"));
        }
        "records" => {
            s.push_str(
                "# the record kinds of a .dkm ([[service.record]])\nRECORD_KIND: dict[str, int] = {\n",
            );
            let mut kinds: Vec<_> = sdk.records.kinds.iter().collect();
            kinds.sort_by(|a, b| (&a.1.service, a.1.id).cmp(&(&b.1.service, b.1.id)));
            for (n, k) in &kinds {
                let _ = writeln!(s, "    {n:?}: {},", k.id);
            }
            s.push_str("}\n\n# the name hash of the service that owns each record kind: a KEYS group of header table version 4 names (service, local kind)\nRECORD_SERVICE: dict[str, int] = {\n");
            for (n, k) in &kinds {
                let _ = writeln!(s, "    {n:?}: 0x{:08X},", dkheader::name_hash(&k.service));
            }
            s.push_str("}\n\n# the resources of a module's uses ([records.resources])\nRESOURCE: dict[str, int] = {\n");
            let mut res: Vec<_> = sdk.records.resources.iter().collect();
            res.sort_by_key(|(_, r)| r.id);
            for (n, r) in &res {
                let _ = writeln!(s, "    {n:?}: {},", r.id);
            }
            s.push_str("}\n\n# the pool (owner hash, name hash) each resource is in header table version 4: a USES item names a pool\nRESOURCE_POOL: dict[str, tuple[int, int]] = {\n");
            for (n, r) in &res {
                let _ = writeln!(
                    s,
                    "    {n:?}: (0x{:08X}, 0x{:08X}),",
                    dkheader::name_hash(&r.owner),
                    dkheader::name_hash(&r.pool)
                );
            }
            s.push_str("}\n");
        }
        "commands" => {
            s.push_str("CMD: dict[str, int] = {\n");
            for (n, v) in by_value(&p.commands) {
                let _ = writeln!(s, "    {n:?}: 0x{v:02X},");
            }
            s.push_str("}\n");
            for (n, v) in by_value(&p.commands) {
                let _ = writeln!(s, "CMD_{n} = 0x{v:02X}");
            }
            s.push_str("\nSERVICE_CMD: dict[str, int] = {\n");
            for (n, v) in by_value(&p.service) {
                let _ = writeln!(s, "    {n:?}: 0x{v:02X},");
            }
            s.push_str("}\n");
        }
        "status" => {
            s.push_str("STATUS: dict[int, tuple[str, str]] = {\n");
            for (n, st) in by_code(&p.status) {
                py_status(&mut s, n, st);
            }
            s.push_str("}\n\nLOAD_STATUS: dict[int, tuple[str, str]] = {\n");
            for (n, st) in by_code(&sdk.load.status) {
                py_status(&mut s, n, st);
            }
            s.push_str("}\n");
        }
        "caps" => {
            s.push_str("CAP: dict[str, int] = {\n");
            for (n, bit) in by_value(&p.caps) {
                let _ = writeln!(s, "    {n:?}: {bit},");
            }
            s.push_str("}\n");
        }
        "pools" => {
            s.push_str("# why a pool's limit is what it is: the `limit kind` byte of a CAPACITY entry (dkheader::limit_kind)\nLIMIT_KIND: dict[str, int] = {\n");
            for (n, v) in LIMIT_KINDS {
                let _ = writeln!(s, "    {n:?}: {v},");
            }
            s.push_str("}\n");
        }
        "ranges" => {
            s.push_str("RANGES: dict[str, tuple[int, int]] = {\n");
            for (n, [first, last]) in &p.ranges {
                let _ = writeln!(s, "    {n:?}: (0x{first:02X}, 0x{last:02X}),");
            }
            s.push_str("}\n");
        }
        "settings" => {
            let st = &sdk.settings;
            let _ = write!(
                s,
                "SETTINGS_SECTORS = {}  # one copy of the settings record\nSETTINGS_COPIES = {}\nSETTINGS_KEY_MAX = {}\nSETTINGS_VALUE_MAX = {}\n",
                st.sectors, st.copies, st.key_max, st.value_max
            );
            s.push_str("\n# (prefix, how a host reader decodes the value)\nSETTINGS_KEYS: tuple[tuple[str, str], ...] = (\n");
            for k in &st.key {
                let _ = writeln!(s, "    ({:?}, {:?}),", k.prefix, k.value);
            }
            s.push_str(")\n");
        }
        _ => unreachable!("no Python protocol family {family}"),
    }
    s
}

/// One `[code, name, text]` row of a TypeScript status table, as Prettier prints it.
fn ts_row(s: &mut String, code: impl std::fmt::Display, name: &str, text: &str) {
    let one = format!("  [{code}, '{name}', {}],", ts_str(text));
    if one.chars().count() <= TS_WIDTH {
        s.push_str(&one);
        s.push('\n');
    } else {
        let _ = writeln!(
            s,
            "  [\n    {code},\n    '{name}',\n    {},\n  ],",
            ts_str(text)
        );
    }
}

/// One family of the TypeScript folder. Written as Prettier prints it (the web workspace is checked with `prettier --check`).
fn ts_family(sdk: &Sdk, family: &str) -> String {
    let p = &sdk.protocol;
    let mut s = String::new();
    match family {
        "limits" => {
            let _ = writeln!(s, "export const PROTO_VERSION = {};", p.version);
            for (n, v) in p.limits.all() {
                let _ = writeln!(s, "export const {n} = {v};");
            }
            s.push_str("\n/** The `.dkm` loader's format limits (`[limits.format]`). */\n");
            for (n, v) in format_limits(sdk) {
                let _ = writeln!(s, "export const {n} = {v};");
            }
            let _ = writeln!(s, "export const H_ROLE = {};", header_const(sdk, "H_ROLE"));
        }
        "services" => {
            s.push_str(
                "/** The services the runtime image provides itself: the names of `[handle] services` that no `.dks` provider supplies (a `[[service]]` without `rust` and with no static row). A module's NEEDS may name them; every other name needs a `.dks`. */\n",
            );
            let names: Vec<String> = runtime_service_names(sdk)
                .iter()
                .map(|n| format!("'{n}'"))
                .collect();
            let one = format!(
                "export const RUNTIME_SERVICE_NAMES = [{}];",
                names.join(", ")
            );
            if one.chars().count() <= TS_WIDTH {
                let _ = writeln!(s, "{one}");
            } else {
                s.push_str("export const RUNTIME_SERVICE_NAMES = [\n");
                for n in &names {
                    let _ = writeln!(s, "  {n},");
                }
                s.push_str("];\n");
            }
        }
        "records" => {
            s.push_str("/** The record kinds of a `.dkm` (`[[service.record]]`). */\nexport const RECORD_KIND = {\n");
            let mut kinds: Vec<_> = sdk.records.kinds.iter().collect();
            kinds.sort_by(|a, b| (&a.1.service, a.1.id).cmp(&(&b.1.service, b.1.id)));
            for (n, k) in &kinds {
                let _ = writeln!(s, "  {n}: {},", k.id);
            }
            s.push_str("} as const;\n\n/** The name hash of the service that owns each record kind: a KEYS group of header table version 4 names (service, local kind). */\nexport const RECORD_SERVICE = {\n");
            for (n, k) in &kinds {
                let _ = writeln!(s, "  {n}: 0x{:08x},", dkheader::name_hash(&k.service));
            }
            s.push_str("} as const;\n\n/** The resources of a module's `uses` (`[records.resources]`). */\nexport const RESOURCE = {\n");
            let mut res: Vec<_> = sdk.records.resources.iter().collect();
            res.sort_by_key(|(_, r)| r.id);
            for (n, r) in &res {
                let _ = writeln!(s, "  {n}: {},", r.id);
            }
            s.push_str("} as const;\n\n/** The pool (owner hash, name hash) each resource is in header table version 4: a USES item names a pool. */\nexport const RESOURCE_POOL = {\n");
            for (n, r) in &res {
                let _ = writeln!(
                    s,
                    "  {n}: [0x{:08x}, 0x{:08x}],",
                    dkheader::name_hash(&r.owner),
                    dkheader::name_hash(&r.pool)
                );
            }
            s.push_str("} as const;\n");
        }
        "commands" => {
            s.push_str("export const CMD = {\n");
            for (n, v) in by_value(&p.commands) {
                let _ = writeln!(s, "  {n}: {v:#04x},");
            }
            s.push_str("} as const;\n\n");
            s.push_str("/** The commands of run-time service modules (`[protocol.service]`). */\nexport const SERVICE_CMD = {\n");
            for (n, v) in by_value(&p.service) {
                let _ = writeln!(s, "  {n}: {v:#04x},");
            }
            s.push_str("} as const;\n");
        }
        "status" => {
            for (name, table) in [("STATUS", &p.status), ("LOAD_STATUS", &sdk.load.status)] {
                let _ = writeln!(
                    s,
                    "/** [code, name, text] */\nexport const {name}: [number, string, string][] = ["
                );
                for (n, st) in by_code(table) {
                    ts_row(&mut s, st.code, n, &st.text);
                }
                s.push_str("];\n\n");
            }
            s.push_str("/** The state of a module of the boot selection (LOADS v2): [code, name, text] */\nexport const LOAD_STATE: [number, string, string][] = [\n");
            let mut states: Vec<_> = sdk.load.state.iter().collect();
            states.sort_by_key(|(_, st)| st.code);
            for (n, st) in states {
                ts_row(&mut s, st.code, n, &st.text);
            }
            s.push_str("];\n");
        }
        "caps" => {
            s.push_str("export const CAP = {\n");
            for (n, bit) in by_value(&p.caps) {
                let _ = writeln!(s, "  {n}: {bit},");
            }
            s.push_str("} as const;\n");
        }
        "ranges" => {
            s.push_str("/** The command numbers a module may register: [first, last]. */\nexport const RANGES = {\n");
            for (n, [first, last]) in &p.ranges {
                let _ = writeln!(s, "  {n}: [{first:#04x}, {last:#04x}],");
            }
            s.push_str("} as const;\n");
        }
        "pools" => {
            s.push_str("/** Why a pool's limit is what it is: the `limit kind` byte of a CAPACITY entry (`dkheader::limit_kind`). */\nexport const LIMIT_KIND = {\n");
            for (n, v) in LIMIT_KINDS {
                let _ = writeln!(s, "  {n}: {v},");
            }
            s.push_str("} as const;\n");
        }
        "log" => ts_log(sdk, &mut s),
        _ => unreachable!("no TypeScript protocol family {family}"),
    }
    s
}

/// The LOG event tables of the TypeScript folder.
fn ts_log(sdk: &Sdk, s: &mut String) {
    s.push_str("/** The `kind` of a LOG event. */\nexport const LOG_KIND = {\n");
    for k in &sdk.log.kind {
        let _ = writeln!(s, "  {}: {},", k.name, k.id);
    }
    s.push_str(
        "} as const;\n\n/** The kind of a LOG event by id: its name and the names of its five arguments (\"-\": not used). */\nexport const LOG_KINDS: Record<number, [string, [string, string, string, string, string]]> = {\n",
    );
    for k in &sdk.log.kind {
        let args: Vec<String> = k.args.iter().map(|a| ts_str(a)).collect();
        let args = args.join(", ");
        let one = format!("  {}: [{}, [{args}]],", k.id, ts_str(&k.name));
        if one.chars().count() <= TS_WIDTH {
            s.push_str(&one);
            s.push('\n');
        } else {
            let _ = writeln!(
                s,
                "  {}: [\n    {},\n    [{args}],\n  ],",
                k.id,
                ts_str(&k.name)
            );
        }
    }
    s.push_str("};\n\n/** `MACHINE_FAULT` argument 1, low byte: what the DSP guard found. */\nexport const GUARD_KINDS: Record<number, string> = {\n");
    for (id, name) in guards(sdk).expect("parse checked the guard kinds") {
        let _ = writeln!(s, "  {id}: {},", ts_str(name));
    }
    let l = &sdk.log;
    let _ = write!(
        s,
        "}};\n\n/** The `flags` word of a LOG event: the error bit, the keep bit, and the level and the source (module record index + 1, 0 = the runtime) as shift and mask. */\nexport const LOG_FLAGS = {{\n  ERROR: {},\n  KEEP: {},\n  LEVEL_SHIFT: {},\n  LEVEL_MASK: {},\n  SOURCE_SHIFT: {},\n  SOURCE_MASK: {},\n}} as const;\n\n",
        l.f_error, l.f_keep, l.level_shift, l.level_mask, l.source_shift, l.source_mask
    );
    let levels: Vec<String> = LEVELS.iter().map(|n| ts_str(n)).collect();
    let _ = writeln!(
        s,
        "/** The level names, by number. */\nexport const LOG_LEVELS = [{}] as const;",
        levels.join(", ")
    );
    let phases: Vec<String> = sdk.spans.phases.iter().map(|n| ts_str(n)).collect();
    let _ = write!(
        s,
        "\n/** The service tick phases of the profiling spans (owner `0x100 | p`), by number. */\nexport const SPAN_PHASES = [{}] as const;\n\n/** The poll slots of the profiling spans (owner `0x200 | i`). */\nexport const SPAN_POLLS = {};\n",
        phases.join(", "),
        sdk.spans.polls
    );
}
