//! The `IDENTITY` entry of a content module's header: what `[module]` of its `module.toml` says the module is (`type`, `category`, `author`). The version is the file
//! header's own word (`Options::version`), not repeated here.

use crate::error::*;
use crate::module::{ModuleInfo, ModuleKind};

/// The names of a declared enum, comma separated, for an error text.
fn names(list: &[(&str, u8)]) -> String {
    list.iter().map(|(n, _)| *n).collect::<Vec<_>>().join(", ")
}

/// The identity the packer writes for the module; `None` for a framework (an internal module the store never lists). `type` and `category` are looked up in the declaration of
/// `sdk/decl` and refused when it does not list them; `author` is one to 15 printable ASCII characters.
pub fn identity_of(m: &ModuleInfo) -> Result<Option<dkheader::Identity>> {
    if m.kind == ModuleKind::Framework {
        return Ok(None);
    }
    // the manifest string of the type is the serde name of `ModuleKind`
    let name = toml::Value::try_from(m.kind)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_default();
    let kind = dkheader::type_of(&name).ok_or_else(|| {
        err!(
            "{}: [module] type {:?} of its module.toml is not a module type; the types are: {}",
            m.id,
            name,
            names(&dkheader::module_type::NAMES)
        )
    })?;
    let category = dkheader::category_of(&m.category).ok_or_else(|| {
        err!(
            "{}: [module] category {:?} of its module.toml is not a category; the categories are: {}",
            m.id,
            m.category,
            names(&dkheader::category::NAMES)
        )
    })?;
    dkheader::Identity::new(kind, category, &m.author)
        .map(Some)
        .ok_or_else(|| {
            err!(
                "{}: [module] author {:?} must be 1 to {} printable ASCII characters",
                m.id,
                m.author,
                dkheader::AUTHOR_BYTES - 1
            )
        })
}

#[cfg(test)]
mod tests;
