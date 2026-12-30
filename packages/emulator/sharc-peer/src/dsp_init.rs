//! The initialised DSP states kept on disk: a changed DSP section runs from raw reset to idle once per distinct input
//! (`dsp_core::initialize_cold_dsp`), and later cold boots import the stored state.
//!
//! This module owns the entries: their names, their bytes and the rule of reuse. The host owns the files ([`DspInitStore`]).
//! An entry's name is a digest of: the format and the initialisation rule, the bytes of the loaded core library, the host
//! engine's sources and target ([`ENGINE_IDENTITY`]), the Cranelift version, the DSP image, `cold.state` and its clock, the
//! DSP patch, the idle loop, and the `SHARC_*` and `DSP_*` environment with the content of a file a value names. A core
//! that is linked in (a `--gen` build) has no library to name, so nothing is stored or reused for it.

use std::{
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};

use sha2::{Digest, Sha256};

use crate::dsp_core::EngineInputs;
use sharc_native::GenCore;

#[cfg(test)]
mod tests;

/// The layout of an entry and of its name. Bump it when either changes.
const FORMAT: u32 = 2;
const MAGIC: &[u8; 8] = b"DSPINIT1";
const HEADER: usize = 8 + 8 + 8 + 32;
/// The digest of the host-side engine sources (`build.rs`).
pub const ENGINE_IDENTITY: &str = env!("SHARC_PEER_ENGINE_SHA256");

/// Where the entries live. Every method is safe to fail: a lost entry only loses the reuse.
pub trait DspInitStore: Send + Sync + std::fmt::Debug {
    /// The bytes of the entry `name`, if it can be read.
    fn read(&self, name: &str) -> Option<Vec<u8>>;
    /// Publish `data` as the entry `name` in one step, replacing one that is there.
    fn publish(&self, name: &str, data: &[u8]) -> Result<(), String>;
    /// The entry `name` was reused now (orders the eviction).
    fn used(&self, name: &str);
}

/// What an entry's name is made from.
struct KeyParts<'a> {
    /// The digest of the core library's bytes.
    library: &'a [u8; 32],
    engine: &'a str,
    cranelift: &'a str,
    inputs: &'a EngineInputs,
    env: &'a [u8],
}

fn entry_name(parts: &KeyParts) -> String {
    let KeyParts {
        library,
        engine,
        cranelift,
        inputs,
        env,
    } = parts;
    let mut hash = Sha256::new();
    let mut put = |field: &[u8]| {
        hash.update((field.len() as u64).to_le_bytes());
        hash.update(field);
    };
    put(&FORMAT.to_le_bytes());
    put(crate::dsp_core::init_rule().as_bytes());
    put(*library);
    put(engine.as_bytes());
    put(cranelift.as_bytes());
    put(&inputs.image);
    put(&inputs.state);
    put(&inputs.clock_base.to_le_bytes());
    put(format!("{:?}", inputs.patch).as_bytes());
    put(format!("{:?}", inputs.idle).as_bytes());
    put(env);
    let hex: String = hash.finalize()[..16]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    format!("dsp-init-{hex}.bin")
}

/// The part of the environment the engine reads: every `SHARC_*` and `DSP_*` variable, and the content of a file its value
/// names (`@FILE` region lists, a backend library).
fn env_identity(
    vars: impl IntoIterator<Item = (String, String)>,
    read: impl Fn(&Path) -> Option<Vec<u8>>,
) -> Vec<u8> {
    let mut vars: Vec<_> = vars
        .into_iter()
        .filter(|(k, _)| k.starts_with("SHARC_") || k.starts_with("DSP_"))
        .collect();
    vars.sort();
    let mut out = Vec::new();
    for (name, value) in vars {
        let file = read(Path::new(value.strip_prefix('@').unwrap_or(&value)));
        for field in [name.as_bytes(), value.as_bytes()] {
            out.extend((field.len() as u64).to_le_bytes());
            out.extend(field);
        }
        match file {
            Some(content) => {
                out.push(1);
                out.extend(Sha256::digest(content));
            }
            None => out.push(0),
        }
    }
    out
}

/// The digest of the bytes of the library `core` was loaded from; none for a linked core, and when those bytes cannot be
/// read any more.
fn library_digest(core: &GenCore) -> Option<[u8; 32]> {
    sharc_native::core_lib::library_of(core)?.digest(|bytes| Sha256::digest(bytes).into())
}

fn digest(name: &str, clock_base: u64, state: &[u8]) -> [u8; 32] {
    let mut hash = Sha256::new();
    hash.update((name.len() as u64).to_le_bytes());
    hash.update(name.as_bytes());
    hash.update(clock_base.to_le_bytes());
    hash.update(state);
    hash.finalize().into()
}

fn encode(name: &str, clock_base: u64, state: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(HEADER + state.len());
    out.extend(MAGIC);
    out.extend(clock_base.to_le_bytes());
    out.extend((state.len() as u64).to_le_bytes());
    out.extend(digest(name, clock_base, state));
    out.extend(state);
    out
}

/// `(clock_base, state)` of the entry `name`, or none when the bytes are not exactly that entry.
fn decode(name: &str, data: &[u8]) -> Option<(u64, Vec<u8>)> {
    if data.len() < HEADER || &data[..8] != MAGIC {
        return None;
    }
    let clock_base = u64::from_le_bytes(data[8..16].try_into().ok()?);
    let len = u64::from_le_bytes(data[16..24].try_into().ok()?);
    let state = &data[HEADER..];
    if len != state.len() as u64 || data[24..HEADER] != digest(name, clock_base, state) {
        return None;
    }
    Some((clock_base, state.to_vec()))
}

/// The initialised inputs of `name`: the stored entry, or `run`'s result, which is then published. `true` says reused. A
/// failed or cancelled `run` publishes nothing.
fn reuse_or_run(
    store: &dyn DspInitStore,
    name: &str,
    mut inputs: EngineInputs,
    cancel: &AtomicBool,
    run: impl FnOnce(EngineInputs) -> Result<EngineInputs, String>,
) -> Result<(EngineInputs, bool), String> {
    let cancelled = || cancel.load(Ordering::Relaxed);
    if cancelled() {
        return Err("cancelled".into());
    }
    if let Some((clock_base, state)) = store.read(name).and_then(|data| decode(name, &data)) {
        store.used(name);
        inputs.state = state;
        inputs.clock_base = clock_base;
        inputs.patch = None;
        return Ok((inputs, true));
    }
    let ready = run(inputs)?;
    if !cancelled()
        && let Err(e) = store.publish(name, &encode(name, ready.clock_base, &ready.state))
    {
        eprintln!("DSP start: the initialised state is not kept: {e}");
    }
    Ok((ready, false))
}

/// [`crate::dsp_core::initialize_cold_dsp`], run once per distinct input when `store` is given. `true` says the stored state
/// was used.
pub fn initialize(
    store: Option<&dyn DspInitStore>,
    core: &'static GenCore,
    inputs: EngineInputs,
    cancel: &AtomicBool,
    progress: impl FnMut(u64),
) -> Result<(EngineInputs, bool), String> {
    let run = |inputs| crate::dsp_core::initialize_cold_dsp(core, inputs, cancel, progress);
    let Some((store, library)) = store.and_then(|s| Some((s, library_digest(core)?))) else {
        return Ok((run(inputs)?, false));
    };
    let env = env_identity(
        std::env::vars_os()
            .filter_map(|(k, v)| Some((k.into_string().ok()?, v.to_string_lossy().into_owned()))),
        |path| {
            // a regular file only: a value may name a pipe or a device
            path.is_file().then(|| std::fs::read(path).ok()).flatten()
        },
    );
    let name = entry_name(&KeyParts {
        library: &library,
        engine: ENGINE_IDENTITY,
        cranelift: sharc_fast_cl::CRANELIFT_VERSION,
        inputs: &inputs,
        env: &env,
    });
    reuse_or_run(store, &name, inputs, cancel, run)
}
