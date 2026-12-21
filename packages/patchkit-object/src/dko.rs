//! `.dko.json`: a relocatable object in canonical JSON (sorted keys, integers only), made by `patchkit build` (`crate::build`) from a toolchain's
//! output and consumed by the linker. The model, the reader and the ISA check record live in `dksharc::dko`, the one reader of the format
//! (the module DSP analysis and the workbench read the same objects); patchkit re-exports them.
//!
//! Units: ColdFire sections and symbols are bytes. SHARC+ text sections hold the instruction parcels in
//! boot-stream order (each 16-bit parcel little endian); text symbol values and relocation offsets count
//! parcels; data sections and their symbols count bytes. A SHARC relocation writes the target's natural
//! address: the short-word pc for a text symbol, the byte address for a data symbol or an extern value.

pub use dksharc::dko::{
    Dko, DkoReloc, DkoSection, DkoSymbol, FORMAT, ISA_CHECK_KEY, Names, Provenance, names_path,
    provenance_path,
};

use crate::error::*;
use std::path::Path;

/// The text of the object file `object`. A core object (one with a sidecar, or under `runtime/` and `services/` `build/`, in a repository) comes through the objects store
/// ([`crate::objstore::Store::object_text`]: the file is made equal to the store's build); any other file is read as it is.
pub fn read_object(object: &Path) -> Result<String> {
    read_object_with(object, &crate::keys::NoKeys)
}

/// [`read_object`] with a builder that can compute the key of a core object: a stale sidecar is refused, never trusted.
pub fn read_object_with(object: &Path, keys: &dyn crate::keys::Keys) -> Result<String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let dir = object.parent().unwrap_or(Path::new("."));
        if let Some(store) = crate::objstore::Store::for_dir(dir)
            && (provenance_path(object).is_some_and(|p| p.is_file())
                || store.is_core_object(object))
        {
            return store.object_text_with(object, keys);
        }
    }
    #[cfg(target_arch = "wasm32")]
    let _ = keys;
    std::fs::read_to_string(object).map_err(|e| err!("{}: {e}", object.display()))
}

/// Make the core object `object` the store's build of `hash`, which a builder computed from the sources (the sidecar is written with it). False
/// when there is no store, it does not hold the build, or it cannot be read: the caller builds the object.
pub fn adopt_computed(object: &Path, hash: &str) -> bool {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let dir = object.parent().unwrap_or(Path::new("."));
        if let Some(store) = crate::objstore::Store::for_dir(dir)
            && store.is_core_object(object)
        {
            return store.adopt_computed(object, hash).unwrap_or(false);
        }
    }
    #[cfg(target_arch = "wasm32")]
    let _ = (object, hash);
    false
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
