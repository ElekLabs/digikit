//! The platform needs of a module: which of its `requires` the file records for the device to check (the header table's platform needs).
//!
//! The owner of the rule is [`KnownModules`], the facts of every module a pack can name: the library it packs from, and the manifests a caller adds
//! when its library holds only the module (the browser build, which reads them from the repository's side of the build). Both builds take this path.

use crate::error::*;
use crate::module::{Library, Module, ModuleInfo, ModuleRole};
use serde::Deserialize;
use std::collections::BTreeMap;

/// What a pack needs to know of a module to tell its role in a `requires`: its category and role.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Fact {
    category: String,
    role: Option<ModuleRole>,
}

impl Fact {
    fn of(info: &ModuleInfo) -> Fact {
        Fact {
            category: info.category.clone(),
            role: info.role,
        }
    }

    /// A platform module of the image: `category = "core"`, `role = "adapter"`.
    fn is_platform(&self) -> bool {
        self.category == "core" && self.role == Some(ModuleRole::Adapter)
    }
}

#[derive(Deserialize)]
struct Header {
    module: ModuleInfo,
}

/// The modules a pack can name, by id.
#[derive(Clone, Debug, Default)]
pub struct KnownModules {
    facts: BTreeMap<String, Fact>,
}

impl KnownModules {
    /// The modules of `lib`, then the modules of the `module.toml` texts `manifests` (each read for its `[module]` table only; the library's own entry wins).
    pub fn new(lib: &Library, manifests: &[String]) -> Result<KnownModules> {
        let mut facts = BTreeMap::new();
        for text in manifests {
            let h: Header =
                toml::from_str(text).map_err(|e| err!("a known module.toml is unreadable: {e}"))?;
            facts.insert(h.module.id.clone(), Fact::of(&h.module));
        }
        for m in &lib.modules {
            facts.insert(m.id().to_string(), Fact::of(&m.manifest.module));
        }
        Ok(KnownModules { facts })
    }

    /// The ids `m` requires that are platform modules, in the order of its `requires`: each is a platform need of the file, which the image's `platform_set` meets.
    /// A `requires` of another known module only orders a build and is no need of the file. An id that is no known module is refused with the module and the id: the
    /// file would otherwise lose the need without a word. A service's `requires` are not packed as needs yet: the images carry no `platform_set` until
    /// `patchkit apply` writes it (the tables lane), and every service of the repository requires a platform module, so each would be refused by every image.
    pub fn platform_needs(&self, m: &Module) -> Result<Vec<String>> {
        if m.manifest.module.role == Some(ModuleRole::Service) {
            return Ok(Vec::new());
        }
        let mut needs = Vec::new();
        for id in &m.manifest.module.requires {
            let fact = self.facts.get(id).ok_or_else(|| {
                err!(
                    "{}: requires {id}, which is no known module (a platform module of the firmware, or a module that orders the build)",
                    m.id()
                )
            })?;
            if fact.is_platform() {
                needs.push(id.clone());
            }
        }
        Ok(needs)
    }
}

#[cfg(test)]
mod tests;
