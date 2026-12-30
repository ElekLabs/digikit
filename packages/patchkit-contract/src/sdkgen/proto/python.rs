//! The Python package `tools/device/dkproto/`: a file per message family and the barrel `__init__.py`.

use super::super::*;

/// The families of the Python package, in the order ruff sorts the barrel imports.
const PY_FAMILIES: [&str; 8] = [
    "caps", "commands", "limits", "pools", "ranges", "records", "settings", "status",
];

/// The outputs of the package: (path relative to the repository root, text).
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
    out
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
