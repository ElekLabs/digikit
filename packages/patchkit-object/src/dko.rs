//! `.dko.json`: a relocatable object in canonical JSON (sorted keys, integers only), made by `patchkit build` (`crate::build`) from a toolchain's
//! output and consumed by the linker. The model, the reader and the ISA check record live in `dksharc::dko`, the one reader of the format
//! (the module DSP analysis and the workbench read the same objects); patchkit re-exports them.
//!
//! Units: ColdFire sections and symbols are bytes. SHARC+ text sections hold the instruction parcels in
//! boot-stream order (each 16-bit parcel little endian); text symbol values and relocation offsets count
//! parcels; data sections and their symbols count bytes. A SHARC relocation writes the target's natural
//! address: the short-word pc for a text symbol, the byte address for a data symbol or an extern value.

pub use dksharc::dko::{
    Dko, DkoReloc, DkoSection, DkoSymbol, FORMAT, ISA_CHECK_KEY, Names, Origin, Provenance,
    names_path, origin_path, provenance_path,
};

use crate::error::*;
use std::path::Path;

/// The text of the object file `object`. A core object (one with a committed sidecar) is the build of the sources its sidecar names, or
/// the read fails ([`crate::objstore::current_text`] is the lookup order: its origin note, then the store); any other file is read as it is.
pub fn read_object(object: &Path) -> Result<String> {
    #[cfg(not(target_arch = "wasm32"))]
    if provenance_path(object).is_some_and(|p| p.is_file()) {
        use crate::objstore::{Store, current_text, not_current, wanted};
        let want = wanted(object)?;
        let store = Store::for_dir(object.parent().unwrap_or(Path::new(".")));
        return current_text(object, &want, store.as_ref())?
            .ok_or_else(|| not_current(object, &want));
    }
    std::fs::read_to_string(object).map_err(|e| err!("{}: {e}", object.display()))
}

/// The object file `object` with the compiler's names (its names sidecar, when it has one): what a reader that shows names reads (address
/// maps, the object diff, the owner and size reports). The section order is the object's. Without a sidecar the names are the object's own.
pub fn read_named(object: &Path) -> Result<Dko> {
    let o = Dko::parse(&read_object(object)?).map_err(|e| err!("{}: {e}", object.display()))?;
    Ok(match Names::read(object) {
        Some(names) => o.named(&names),
        None => o,
    })
}
