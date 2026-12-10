//! `gen_sdk/optional.rs`: the imports that another module provides, as two macros and one constant.

use super::super::*;

/// The text of the file: `OPTIONAL_COUNT` and the two macros of the imports with `requires`.
pub(super) fn source(sdk: &Sdk) -> Result<String> {
    let missing = sdk
        .load
        .status
        .get("E_MISSING")
        .map(|m| m.code)
        .ok_or_else(|| err!("{SOURCE}: [load.status] has no E_MISSING"))?;
    Ok(rust_optional(&imports(sdk)?, missing)
        .trim_start()
        .to_string())
}

/// The imports that another module provides (`requires`), for the runtime crate, as two macros and one constant. `optional_links!` is for the resident core: it
/// declares each import as an external function (patchkit links an `[object] optional` symbol to 0 when its module is not in the image) and `ADDRESSES`, the address of each
/// in the order of `optional_imports!`'s table (null in a host test, which links no other module). `optional_imports!` is for the system package, which links to nothing by
/// symbol: the stub of each import that has `absent`, and `optional::table(addresses)`: per import its name, the address the module gave (0 when absent; the resident core's
/// row of the resident table), the address of the stub (0 when it has none) and the module that provides it. Both are macros because the undefined symbols must belong to
/// the resident object, not to this crate. `OPTIONAL_COUNT` is the length of the list.
fn rust_optional(imps: &[(&Import, Option<Sig>)], missing: i32) -> String {
    let opt: Vec<_> = imps
        .iter()
        .filter(|(im, _)| im.requires.is_some())
        .collect();
    let decl = |sig: &Sig, keep: bool| -> String {
        sig.args
            .iter()
            .enumerate()
            .map(|(i, (t, n))| {
                if keep {
                    format!("{}: {}", rust_name(n), rust_ty(t))
                } else {
                    format!("_a{i}: {}", rust_ty(t))
                }
            })
            .collect::<Vec<_>>()
            .join(", ")
    };
    let ret = |sig: &Sig| -> String {
        if sig.ret.base == "void" && sig.ret.ptr == 0 {
            String::new()
        } else {
            format!(" -> {}", rust_ty(&sig.ret))
        }
    };
    let mut s = format!(
        "\n/// How many imports another module provides (`[[import]] requires`): the length of the resident table's `optional` row.\npub const OPTIONAL_COUNT: usize = {};\n",
        opt.len()
    );
    s.push_str(
        "\n/// The resident core's side of the imports that another module provides: the external functions and the address of each (null in a host test). Expand it once in the\n/// runtime's object; its symbols must be in the `optional` list of the runtime's module.toml.\n#[macro_export]\nmacro_rules! optional_links {\n    () => {\n        #[allow(dead_code, trivial_numeric_casts)]\n        pub mod optional_link {\n            #[allow(unused_imports)]\n            use $crate::api::*;\n            extern \"C\" {\n",
    );
    for (im, sig) in &opt {
        let sig = sig.as_ref().expect("a requires import has a sig");
        let _ = writeln!(
            s,
            "                pub fn {}({}){};",
            im.name,
            decl(sig, true),
            ret(sig)
        );
    }
    let _ = writeln!(
        s,
        "            }}\n\n            /// The address of each import, in the order of the package's `optional::table`: 0 when the module is not in the image.\n            pub const ADDRESSES: [*const (); {}] = [",
        opt.len()
    );
    for (im, _) in &opt {
        let _ = writeln!(
            s,
            "                if cfg!(test) {{ core::ptr::null() }} else {{ {} as *const () }},",
            im.name
        );
    }
    s.push_str("            ];\n        }\n    };\n}\n");
    s.push_str(
        "\n/// The package's side: the stubs for an absent module and the table of the imports. The addresses come from the resident table (`optional_links!`).\n#[macro_export]\nmacro_rules! optional_imports {\n    () => {\n        #[allow(dead_code, trivial_numeric_casts)]\n        pub mod optional {\n            /// What an absent module's import calls: the failure value of the API.\n            pub mod absent {\n                #[allow(unused_imports)]\n                use $crate::api::*;\n",
    );
    for (im, sig) in &opt {
        let (Some(a), Some(sig)) = (&im.absent, sig) else {
            continue;
        };
        let body = if a == "void" {
            String::new()
        } else if a == "missing"
            && im
                .service
                .as_ref()
                .is_some_and(|service| im.name == format!("dk_{}_open", service))
        {
            format!(
                " crate::loader::stub_missing({:?}); {missing} as _",
                im.requires.as_deref().unwrap_or("")
            )
        } else if a == "missing" {
            format!(" {missing} as _")
        } else {
            format!(" {a} as _")
        };
        let _ = writeln!(
            s,
            "                pub unsafe extern \"C\" fn {}({}){} {{{body} }}",
            im.name,
            decl(sig, false),
            ret(sig)
        );
    }
    s.push_str("            }\n\n");
    let _ = writeln!(
        s,
        "            /// (name, address from the module or 0, address of the stub or 0, the module that provides it); `addresses` is the resident table's row.\n            pub fn table(addresses: &[*const (); {}]) -> [(&'static str, usize, usize, &'static str); {}] {{\n                [",
        opt.len(),
        opt.len()
    );
    for (i, (im, _)) in opt.iter().enumerate() {
        let stub = if im.absent.is_some() {
            format!("absent::{} as usize", im.name)
        } else {
            "0".to_string()
        };
        let _ = writeln!(
            s,
            "                    ({:?}, addresses[{i}] as usize, {stub}, {:?}),",
            im.name,
            im.requires.as_deref().unwrap_or("")
        );
    }
    s.push_str("                ]\n            }\n        }\n    };\n}\n");
    s
}
