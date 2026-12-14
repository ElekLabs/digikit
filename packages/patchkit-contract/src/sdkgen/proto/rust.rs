//! The Rust module `packages/dkupload/src/gen_proto/`: a file per message family and the barrel `gen_proto.rs`. The same text, indented, is
//! part of `gen_sdk.rs` (`proto_consts`).

use super::super::*;

/// The families of the Rust module, in the order rustfmt sorts the `mod` and `pub use` lines.
const RS_FAMILIES: [&str; 6] = ["caps", "commands", "limits", "pools", "ranges", "status"];

/// The outputs of the module: (path relative to the repository root, text).
pub(super) fn files(sdk: &Sdk) -> Vec<(String, String)> {
    let mut out = Vec::new();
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
    out
}

/// The protocol's Rust constants, one per line with `indent`; the statuses have type `status_ty`. The families in file order, with the
/// send slots between the core pools and the ranges (`gen_sdk.rs` takes the same text).
pub(crate) fn proto_consts(sdk: &Sdk, indent: &str, status_ty: &str) -> String {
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
