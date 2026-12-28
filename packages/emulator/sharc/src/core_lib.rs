//! A generated core loaded from a library built from `packages/emulator/sharc-core-lib`.
//!
//! The library exports `sharc_core_header` and `sharc_core`. [`load`] reads the header first and
//! refuses the library, naming the differing field, unless it equals the host's own
//! (`sharc_rt::header::HOST`: header version, `sharc-rt` source hash, rustc, target, layouts of
//! `St`, `Mem`, `Insn`, `V`, `Cfg` and `GenCore`). Only then does it hand out the core. A library is
//! never unloaded, so the core is `'static`.
//!
//! Host and library must use the system allocator (no `#[global_allocator]` exists in the workspace:
//! a `Vec` or `Box` made on one side is freed on the other) and the `unwind` panic strategy; the header's
//! `flags` field carries the panic strategy, the optimisation level, the profile and a hash of the
//! rustflags (PGO-only flags excluded: a PGO host and a plain library accept each other), and a library built
//! with other flags is refused.

#![cfg(any(unix, windows))]

mod library_file;
pub use library_file::LibraryFile;

use crate::GenCore;
use sharc_rt::header::{CoreHeader, HOST};
use std::collections::HashMap;
use std::ffi::CString;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

type HeaderFn = unsafe extern "C" fn() -> *const CoreHeader;
type CoreFn = unsafe extern "C" fn() -> *const GenCore;

/// What this process loaded. A library is never unloaded, so nothing is ever removed.
#[derive(Default)]
struct Loaded {
    cores: HashMap<(PathBuf, &'static str), &'static GenCore>,
    /// The file of each path `dlopen` was given, recorded by the first call: the loader answers a later one with the
    /// same image, whatever is at the path then.
    files: HashMap<PathBuf, &'static LibraryFile>,
}

static LOADED: Mutex<Option<Loaded>> = Mutex::new(None);

/// The file the loaded `core` came from; none for a core that is linked in.
pub fn library_of(core: &GenCore) -> Option<&'static LibraryFile> {
    let loaded = LOADED.lock().unwrap();
    let loaded = loaded.as_ref()?;
    let (path, _) = loaded
        .cores
        .iter()
        .find(|(_, c)| std::ptr::eq(**c, core))?
        .0;
    loaded.files.get(path).copied()
}

/// The core of the library at `path`, or why the library is refused. `env_suffix` is the host's
/// (`GenCore::env_suffix`): the table is copied once per library and suffix, with that suffix.
pub fn load(path: &Path, env_suffix: &'static str) -> Result<&'static GenCore, String> {
    // held to the end: the file recorded for a path belongs to the first `dlopen` of it
    let mut loaded = LOADED.lock().unwrap();
    let loaded = loaded.get_or_insert_default();
    let key = (path.to_path_buf(), env_suffix);
    if let Some(core) = loaded.cores.get(&key) {
        return Ok(core);
    }
    let lib = match loaded.files.get(path) {
        Some(_) => dynlib::open(path)?,
        None => {
            let (lib, file) = LibraryFile::while_loading(path, || {
                let lib = dynlib::open(path)?;
                let name = c"sharc_core";
                // SAFETY: `lib` is the handle `dynlib::open` just returned.
                let symbol = unsafe { dynlib::symbol(lib, name) };
                let image = (!symbol.is_null())
                    // SAFETY: SYMBOL is what `dynlib::symbol` returned for a loaded library.
                    .then(|| unsafe { dynlib::image_path(symbol) })
                    .flatten();
                Ok((lib, image.unwrap_or_else(|| path.to_path_buf())))
            })?;
            loaded
                .files
                .insert(path.to_path_buf(), Box::leak(Box::new(file)));
            lib
        }
    };
    let sym = |name: &str| {
        let n = CString::new(name).expect("symbol name");
        // SAFETY: `lib` is the handle `dynlib::open` returned above and stays open for the process.
        let p = unsafe { dynlib::symbol(lib, &n) };
        if p.is_null() {
            Err(format!("{}: no symbol {name}", path.display()))
        } else {
            Ok(p)
        }
    };
    // SAFETY: the symbols are the C ABI of sharc-core-lib; the header is read as its repr(C) type only
    // after its first field (the header version) equals the host's, and the core only after every
    // field matched.
    let core = unsafe {
        let header =
            std::mem::transmute::<*mut std::ffi::c_void, HeaderFn>(sym("sharc_core_header")?);
        let core = std::mem::transmute::<*mut std::ffi::c_void, CoreFn>(sym("sharc_core")?);
        let p = header();
        if p.is_null() {
            return Err(format!("{}: no header", path.display()));
        }
        let version = *(p as *const u32);
        if version != HOST.abi_version {
            return Err(format!(
                "{}: core library refused: header version: library {version}, host {}",
                path.display(),
                HOST.abi_version
            ));
        }
        if let Some(diff) = (*p).first_difference(&HOST) {
            return Err(format!("{}: core library refused: {diff}", path.display()));
        }
        &*core()
    };
    let core: &'static GenCore = Box::leak(Box::new(GenCore {
        env_suffix,
        ..*core
    }));
    // The library has its own instruction table cache: parse it now, not on the first audio block.
    if core.has_image {
        (core.insn_at)(0);
    }
    loaded.cores.insert(key, core);
    Ok(core)
}
