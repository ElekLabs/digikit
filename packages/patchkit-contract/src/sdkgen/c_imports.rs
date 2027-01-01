//! `sdk/include/dk/shared/imports.h` and the headers below it: the prototypes of the service imports (`[[import]]` with `service`; the ones with
//! `kind = "helper"` keep the prototype of their hand-written header). `shared/handles.h` holds the handles and the callback types, the header
//! `<surface>/gen/imports.h` the prototypes of one service (its surface, `surface.rs`), with a Doxygen comment (`import_doc.rs`); `shared/imports.h`
//! includes them all, so a module includes one header.

use super::import_doc;
use super::surface::{self, SHARED};
use super::*;

/// The path of a header below `sdk/include/`: the aggregate and the handles are `shared`, a service's prototypes are in the `gen` folder of its surface.
fn include_path(name: &str) -> String {
    match name {
        "handles" | "imports" => format!("dk/{SHARED}/{name}.h"),
        svc => format!("dk/{}/gen/imports.h", surface::of_service(svc)),
    }
}

/// The guard of the header of `name`.
fn guard(name: &str) -> String {
    format!("DK_GEN_IMPORTS_{}_H", name.to_uppercase().replace('-', "_"))
}

/// A header: the banner, the guard and the body.
fn header(file: &str, purpose: &str, guard: &str, body: &str) -> String {
    format!(
        "/**\n * @file {file}\n *\n * {purpose} */\n/* {HEADER} */\n#ifndef {guard}\n#define {guard}\n\n{body}\n#endif /* {guard} */\n"
    )
}

/// `shared/handles.h`: the opaque handles and the callback types.
fn handles_h(sdk: &Sdk) -> Result<String> {
    let mut s = String::from(
        "#include <stdint.h>\n\n/* Opaque handles ([handle] types): the runtime or the provider module gives one out in `init`. */\n",
    );
    let doc = |name: &str| -> Result<&String> {
        sdk.handle
            .docs
            .get(name)
            .ok_or_else(|| err!("[handle.docs]: no doc for {name}"))
    };
    for h in &sdk.handle.types {
        let _ = writeln!(s, "{}\ntypedef struct {h} {h};", c_doc("", doc(h)?));
    }
    s.push_str("\n/* Callback types ([handle.callbacks]): `arg` is the user-data pointer the module gave with the callback. */\n");
    for (n, sig) in callback_types(sdk)? {
        let _ = writeln!(
            s,
            "{}\ntypedef {};",
            c_doc("", doc(n)?),
            c_decl(&sig.ret, &format!("dk_{n}({})", c_args(&sig)))
        );
    }
    Ok(header(
        &include_path("handles"),
        "The handles and callback types are the types that the service functions use.",
        &guard("handles"),
        &s,
    ))
}

/// `<surface>/gen/imports.h`: the prototypes of the imports of one service, or none when it has no typed import.
fn service_h(svc: &str, imps: &[(&Import, Option<Sig>)]) -> Option<String> {
    let own: Vec<_> = imps
        .iter()
        .filter(|(im, sig)| {
            im.service.as_deref() == Some(svc) && im.kind.is_none() && sig.is_some()
        })
        .collect();
    if own.is_empty() {
        return None;
    }
    let mut s = String::from("#include <dk/shared/handles.h>\n");
    for (im, sig) in own {
        let sig = sig.as_ref().expect("a service import has a sig");
        let need = match (&im.requires, im.absent.as_deref()) {
            (Some(r), Some(a)) => {
                let what = match a {
                    "void" => "does nothing".to_string(),
                    "missing" => "returns DK_E_MISSING".to_string(),
                    n => format!("returns {n}"),
                };
                format!(" Needs {r}: without it, the call {what}.")
            }
            (Some(r), None) => format!(" Needs {r}: without it, the module does not load."),
            _ => String::new(),
        };
        s.push('\n');
        s.push_str(&import_doc::comment(im, sig, svc, &need));
        let _ = writeln!(
            s,
            "{};",
            c_decl(&sig.ret, &format!("{}({})", im.name, c_args(sig)))
        );
    }
    Some(header(
        &include_path(svc),
        &format!(
            "These are the functions of the {svc} service. Each function says where you can call it and which version added it. Context \"init\": only in `init`. \"ui\": the UI task. \"io-step\": only in an I/O step. \"any\": any task, but not an interrupt. \"isr\": also an interrupt."
        ),
        &guard(svc),
        &s,
    ))
}

/// `imports.h` and the headers below it: (path relative to the repository root, text).
pub(super) fn files(sdk: &Sdk) -> Result<Vec<(String, String)>> {
    let imps = imports(sdk)?;
    let mut out = vec![(
        format!("sdk/include/{}", include_path("handles")),
        handles_h(sdk)?,
    )];
    let mut includes = String::from("#include <dk/shared/handles.h>\n");
    // the services of `[handle] services` (the runtime's and the older ones), then the services of a manifest (`[[service]]`): a service file's imports are in the header too
    let manifest = sdk
        .service
        .iter()
        .map(|d| &d.name)
        .filter(|n| !sdk.handle.services.contains(n));
    for svc in sdk.handle.services.iter().chain(manifest) {
        if let Some(text) = service_h(svc, &imps) {
            out.push((format!("sdk/include/{}", include_path(svc)), text));
            let _ = writeln!(includes, "#include <{}>", include_path(svc));
        }
    }
    out.push((
        C_IMPORTS_OUT.to_string(),
        header(
            &include_path("imports"),
            "This header includes the functions of all services, so a module needs one include.\n\n   `patchkit pack` records the newest runtime version that the calls of your module need.",
            "DK_GEN_IMPORTS_H",
            &includes,
        ),
    ));
    Ok(out)
}
