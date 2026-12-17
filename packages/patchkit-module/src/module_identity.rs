//! The `IDENTITY` entry of a content module's header: what `[module]` of its `module.toml` says the module is (`type`, `category`, `author`). The version is the file
//! header's own word (`Options::version`), not repeated here.

use crate::error::*;
use crate::module::{ModuleInfo, ModuleKind};

/// The identity the packer writes for the module; `None` for a framework (an internal module the store never lists). `author` is one to 15 printable ASCII characters.
pub fn identity_of(m: &ModuleInfo) -> Result<Option<dkheader::Identity>> {
    use dkheader::module_type as t;
    let kind = match m.kind {
        ModuleKind::Machine => t::MACHINE,
        ModuleKind::Fx => t::FX,
        ModuleKind::LfoShape => t::LFO_SHAPE,
        ModuleKind::Tool => t::TOOL,
        ModuleKind::Raw => t::RAW,
        ModuleKind::Framework => return Ok(None),
    };
    dkheader::Identity::new(kind, dkheader::category_of(&m.category), &m.author)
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
