//! `gen_sdk/api.rs` and `gen_sdk/api/<provider>.rs`: the imports of a module (`[[import]]`) and the callback types they take (`[handle.callbacks]`).
//! A provider is the `service` of an import. The tables list the imports in the order of the runtime's table, which interleaves providers.

use super::super::*;
use super::{DIR, file};

/// The providers of the imports in table order (the `service` of an import; a compiler helper has none).
fn providers<'a>(imps: &[(&'a Import, Option<Sig>)]) -> Vec<&'a str> {
    let mut v: Vec<&str> = vec![];
    for (im, _) in imps {
        if let Some(s) = im.service.as_deref()
            && !v.contains(&s)
        {
            v.push(s);
        }
    }
    v
}

/// The text of the file of one provider: its callback types and the function types of its imports.
/// A callback type belongs to the provider of the first import that takes it.
fn provider_source(
    svc: &str,
    imps: &[(&Import, Option<Sig>)],
    callbacks: &[(&String, Sig)],
) -> Result<String> {
    let mut s = String::from("// ");
    s.push_str(HEADER);
    s.push_str("\n\n#[allow(unused_imports)]\nuse super::*;\n");
    for (n, sig) in callbacks {
        let owner = imps
            .iter()
            .find(|(_, sig)| {
                sig.iter()
                    .flat_map(|s| s.args.iter())
                    .any(|(t, _)| t.td && t.base == **n)
            })
            .and_then(|(im, _)| im.service.as_deref())
            .ok_or_else(|| err!("{SOURCE}: [handle.callbacks] {n}: no import takes it"))?;
        if owner == svc {
            let _ = writeln!(s, "\n/// The callback type `{n}` of `[handle.callbacks]`.");
            let _ = writeln!(s, "pub type {} = {};", camel(n), rust_fn(sig));
        }
    }
    for (im, sig) in imps {
        if let (None, Some(sig), true) = (&im.kind, sig, im.service.as_deref() == Some(svc)) {
            let _ = writeln!(s, "\n/// `{}`: {}", im.name, im.doc);
            let _ = writeln!(s, "pub type {}Fn = {};", camel(&im.name), rust_fn(sig));
        }
    }
    Ok(s)
}

/// The tables of the imports: the names in the order of the runtime's table, the names of its own table and the ones a service file provides.
fn tables(imps: &[(&Import, Option<Sig>)]) -> String {
    let mut s = String::new();
    s.push_str("/// The names a module may import, in the order of the runtime's table (`[[import]]`).\n");
    let _ = writeln!(s, "pub const IMPORT_NAMES: [&str; {}] = [", imps.len());
    for (im, _) in imps {
        let _ = writeln!(s, "    {:?},", im.name);
    }
    s.push_str("];\n");
    let own: Vec<_> = imps
        .iter()
        .filter(|(im, _)| im.requires.is_none() && !im.provided)
        .collect();
    s.push_str("\n/// The names the runtime's own table holds (`IMPORTS`), in order: the imports without `requires`, and not provided by a service file.\n");
    let _ = writeln!(s, "pub const BUILTIN_NAMES: [&str; {}] = [", own.len());
    for (im, _) in &own {
        let _ = writeln!(s, "    {:?},", im.name);
    }
    s.push_str("];\n");
    let prov: Vec<_> = imps.iter().filter(|(im, _)| im.provided).collect();
    s.push_str("\n/// The imports a service file provides (`provided = true`): (service, import name), in order.\n");
    let _ = writeln!(s, "pub const PROVIDED: [(&str, &str); {}] = [", prov.len());
    for (im, _) in &prov {
        let _ = writeln!(
            s,
            "    ({:?}, {:?}),",
            im.service.as_deref().unwrap_or(""),
            im.name
        );
    }
    s.push_str("];\n");
    s
}

/// `api.rs` and the file of each provider that has a callback type or a typed import.
pub(super) fn files(sdk: &Sdk) -> Result<Vec<(String, String)>> {
    let imps = imports(sdk)?;
    let callbacks = callback_types(sdk)?;
    let mut out = vec![];
    let mut mods = String::new();
    let mut uses = String::new();
    let mut names = providers(&imps);
    names.sort();
    for svc in names {
        let text = provider_source(svc, &imps, &callbacks)?;
        if text.contains("pub type") {
            out.push((format!("{DIR}/api/{svc}.rs"), text));
            let _ = writeln!(mods, "mod {svc};");
            let _ = writeln!(uses, "pub use {svc}::*;");
        }
    }
    let body = format!("{mods}\n{uses}\n{}", tables(&imps));
    out.push(file(
        "api",
        "The imports of a module (`[[import]]`) and the callback types they take (`[handle.callbacks]`).",
        body,
    ));
    Ok(out)
}
