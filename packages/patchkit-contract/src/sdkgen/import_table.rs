//! `runtime/core/src/rs/src/package/gen_import_table.rs`: the rows of the runtime's import table (`IMPORTS`), from the `at` of each import.

use super::*;

/// The file of the rows, which `package/imports.rs` includes.
const OUT: &str = "runtime/core/src/rs/src/package/gen_import_table.rs";

/// The value of `at` for a row of the resident table.
const RESIDENT: &str = "resident";

/// (path relative to the repository root, text).
pub(super) fn file(sdk: &Sdk) -> Result<(String, String)> {
    let mut s = format!("// {HEADER}\n\nimport_table! {{\n");
    for (im, _) in imports(sdk)? {
        let own = im.requires.is_none() && !im.provided;
        let at = match (&im.at, own) {
            (Some(at), true) if at.split("::").all(is_ident) => at,
            (None, false) => continue,
            (_, true) => {
                return Err(err!(
                    "{SOURCE}: [[import]] {}: needs `at`, the module below `package` of its function, or \"{RESIDENT}\"",
                    im.name
                ));
            }
            (Some(_), false) => {
                return Err(err!(
                    "{SOURCE}: [[import]] {}: `at` is only for an import of the runtime's own table",
                    im.name
                ));
            }
        };
        let name = &im.name;
        if at == RESIDENT {
            // the field of `ImportRows` has the name without the underscores of a compiler helper
            let _ = writeln!(s, "    ({name:?}, row {}),", name.trim_start_matches('_'));
        } else {
            let _ = writeln!(s, "    ({name:?}, own crate::package::{at}::{name}),");
        }
    }
    s.push_str("}\n");
    Ok((OUT.to_string(), s))
}
