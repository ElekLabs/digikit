//! The TypeScript folder `packages/dk-session/src/gen_proto/`: a file per message family and the barrel `gen_proto.ts`.

use super::super::*;

/// The families of the TypeScript folder.
const TS_FAMILIES: [&str; 9] = [
    "limits", "services", "records", "commands", "status", "caps", "pools", "ranges", "log",
];

/// The outputs of the folder: (path relative to the repository root, text).
pub(super) fn files(sdk: &Sdk) -> Vec<(String, String)> {
    let mut out = Vec::new();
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
            let rv = runtime_parts(sdk).expect("parse checked the runtime version");
            let _ = writeln!(
                s,
                "/** The runtime release (`[runtime] version`). */\nexport const RUNTIME_VERSION = '{}.{}.{}';",
                rv.0, rv.1, rv.2
            );
            for (n, v) in p.limits.all() {
                let _ = writeln!(s, "export const {n} = {v};");
            }
            s.push_str("\n/** The `.dkm` loader's format limits (`[limits.format]`). */\n");
            for (n, v) in format_limits(sdk) {
                let _ = writeln!(s, "export const {n} = {v};");
            }
            for (n, words) in reserved_modules(sdk) {
                let words: Vec<String> = words.iter().map(|w| ts_str(w)).collect();
                let _ = writeln!(s, "export const {n}: readonly string[] = [{}];", words.join(", "));
            }
            let advice = ts_str(&sdk.limits.format.reserved_module_advice);
            let one = format!("export const RESERVED_MODULE_ADVICE = {advice};");
            if one.chars().count() <= TS_WIDTH {
                let _ = writeln!(s, "{one}");
            } else {
                let _ = writeln!(s, "export const RESERVED_MODULE_ADVICE =\n  {advice};");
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
