//! `.dko.json`: a relocatable object in canonical JSON (sorted keys, integers only), made by `patchkit build` (`crate::build`) from a toolchain's
//! output and consumed by the linker. The model, the reader and the ISA check record live in `dksharc::dko`, the one reader of the format
//! (the module DSP analysis and the workbench read the same objects); patchkit re-exports them.
//!
//! Units: ColdFire sections and symbols are bytes. SHARC+ text sections hold the instruction parcels in
//! boot-stream order (each 16-bit parcel little endian); text symbol values and relocation offsets count
//! parcels; data sections and their symbols count bytes. A SHARC relocation writes the target's natural
//! address: the short-word pc for a text symbol, the byte address for a data symbol or an extern value.

pub use dksharc::dko::{
    Dko, DkoReloc, DkoSection, DkoSymbol, FORMAT, GENERATION, ISA_CHECK_KEY, Names, Origin,
    Provenance, names_path, origin_path, provenance_path,
};

use crate::error::*;
use std::path::Path;

/// The text of the object file `object`. A core object (one with a sidecar, or under `runtime/` and `services/` `build/`, in a repository) is
/// the build of its sources, or the read fails ([`crate::objstore::current_text`] is the lookup order: its origin note, then the store); any
/// other file is read as it is. No builder computes the key here: see [`read_object_with`].
pub fn read_object(object: &Path) -> Result<String> {
    read_object_with(object, &crate::keys::NoKeys)
}

/// [`read_object`] with a builder that can compute the key of a core object: a sidecar the sources do not vouch for is refused, never trusted.
pub fn read_object_with(object: &Path, keys: &dyn crate::keys::Keys) -> Result<String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        use crate::objstore::{Store, current_text, not_current, wanted};
        let store = Store::for_dir(object.parent().unwrap_or(Path::new(".")));
        let sidecar = provenance_path(object).is_some_and(|p| p.is_file());
        if let Some(s) = store
            .as_ref()
            .filter(|s| sidecar || s.is_core_object(object))
        {
            let want = s.key_of(object, keys)?;
            return current_text(object, &want, Some(s))?.ok_or_else(|| not_current(object, &want));
        }
        if sidecar {
            let want = wanted(object)?;
            return current_text(object, &want, None)?.ok_or_else(|| not_current(object, &want));
        }
    }
    #[cfg(target_arch = "wasm32")]
    let _ = keys;
    std::fs::read_to_string(object).map_err(|e| err!("{}: {e}", object.display()))
}

/// The object file `object` with the compiler's names (its names sidecar, when it has one): what a reader that shows names reads (address
/// maps, the object diff, the owner and size reports). The section order is the object's. Without a sidecar the names are the object's own.
pub fn read_named(object: &Path) -> Result<Dko> {
    read_named_with(object, &crate::keys::NoKeys)
}

/// [`read_named`] with a builder that can compute the key of a core object.
pub fn read_named_with(object: &Path, keys: &dyn crate::keys::Keys) -> Result<Dko> {
    let o = Dko::parse(&read_object_with(object, keys)?)
        .map_err(|e| err!("{}: {e}", object.display()))?;
    Ok(match Names::read(object) {
        Some(names) => o.named(&names),
        None => o,
    })
}
