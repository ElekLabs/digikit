//! The system package's shared object: the compiler helpers (`__muldi3`, `__udivdi3`, ...) that its parts use, each defined once.
//!
//! A part of the system package (`[package_part]`) leaves every helper undefined ([`super::cf::Role::PackagePart`]); `[package_shared]` of a
//! module.toml lists the part objects as its sources, and its object is the ColdFire libgcc members that those parts leave undefined, as global
//! symbols. `patchkit syspkg build` links it like a part, with no toolchain: the parts and the package are committed objects, and so is this one.
//! This file is the one place that computes the union of what the parts need.

use super::cf::{Role, nm};
use super::elf;
use super::object_keys::BuildKeys;
use super::toolchain::{self as tc, Env, TempDir};
use crate::dko::Dko;
use crate::error::*;
use crate::keys::Keys;
use sha2::{Digest, Sha256};
use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};

/// The name of the shared object in its sections and local symbols.
const NAME: &str = "package-shared";

/// The helpers that the `parts` use: every undefined name of a part that no part defines and that is in `library` (the names the libgcc
/// defines). A name that is not in `library` is left alone: the package defines it, or the link refuses it as undefined.
pub fn union(parts: &[Dko], library: &HashSet<String>) -> Vec<String> {
    let defined: BTreeSet<&str> = parts
        .iter()
        .flat_map(|p| &p.symbols)
        .filter(|s| s.section.is_some())
        .map(|s| s.name.as_str())
        .collect();
    parts
        .iter()
        .flat_map(|p| &p.symbols)
        .filter(|s| s.section.is_none())
        .map(|s| s.name.as_str())
        .filter(|n| library.contains(*n) && !defined.contains(n))
        .map(String::from)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

/// The `source_sha256` of the shared object: the sources hashes of its parts and the toolchain record. The object is a function of those and
/// of the libgcc, which the toolchain record names. A part's hash is the one computed from its sources now ([`BuildKeys`]), never read from
/// a sidecar the sources have not vouched for; a part whose hash cannot be computed here fails the hash, naming it.
pub fn source_hash(env: &Env, parts: &[PathBuf]) -> Result<String> {
    Ok(hash_of(
        &part_keys(parts, &BuildKeys::new())?,
        &env.toolchain_id()?,
    ))
}

/// The key of each part from `keys` (the hash of its sources now); the first part that has none is named in the error.
fn part_keys(parts: &[PathBuf], keys: &dyn Keys) -> Result<Vec<String>> {
    parts
        .iter()
        .map(|p| {
            keys.computed(p).ok_or_else(|| {
                err!(
                    "{}: the hash of the sources of this part cannot be computed here (is its toolchain installed?)",
                    p.display()
                )
            })
        })
        .collect()
}

/// The shared object's hash over its parts' keys, in order, and the toolchain record.
fn hash_of(part_keys: &[String], toolchain: &str) -> String {
    let mut h = Sha256::new();
    for k in part_keys {
        h.update(k.as_bytes());
        h.update([0u8]);
    }
    h.update(toolchain.as_bytes());
    hex(&h.finalize())
}

fn hex(b: &[u8]) -> String {
    crate::error::hex(b)
}

/// Build the shared object of the part objects `parts`.
pub fn build(env: &Env, parts: &[PathBuf]) -> Result<Dko> {
    let keys = BuildKeys::new();
    let objects = parts
        .iter()
        .map(|p| {
            let text = crate::dko::read_object_with(p, &keys)?;
            Dko::parse(&text).map_err(|e| err!("{}: {e}", p.display()))
        })
        .collect::<Result<Vec<_>>>()?;
    let lib = env
        .libgcc_cf()
        .ok_or_else(|| err!("the ColdFire libgcc ({}) is not built", tc::LIBGCC_CF_NAME))?;
    let library: HashSet<String> = nm(env, &lib, &["-g", "--defined-only"])?
        .into_iter()
        .collect();
    let names = union(&objects, &library);
    let tmp = TempDir::new("pk-shared-")?;
    let out = tmp.path().join("shared.o");
    let mut args = tc::strs(&["-r", "-o"]);
    args.push(out.display().to_string());
    if names.is_empty() {
        return Err(err!("no part of the package uses a compiler helper"));
    }
    for n in &names {
        args.extend(["-u".to_string(), n.clone()]);
    }
    args.push(lib.display().to_string());
    tc::run(&env.m68k("ld")?, &args, None)
        .map_err(|e| err!("ld -r with {} {}", tc::LIBGCC_CF_NAME, e.0))?;
    tc::run(
        &env.m68k("objcopy")?,
        &[
            "--remove-section=.eh_frame".to_string(),
            out.display().to_string(),
        ],
        None,
    )?;
    let mut proto = elf::proto_from_elf(&tc::read(&out)?)?;
    Role::PackagePart {
        name: NAME.to_string(),
    }
    .shape(&mut proto);
    let mut toolchain: std::collections::BTreeMap<String, String> =
        env.toolchain_version()?.into_iter().collect();
    toolchain.remove("cflags");
    super::cf::dko_from_proto(&proto, toolchain, None)
}

#[cfg(test)]
mod tests;

/// Where the part objects of the shared object are (relative to the module directory); the paths a [`build`] reads.
pub fn part_paths(moddir: &Path, sources: &[String]) -> Vec<PathBuf> {
    sources.iter().map(|s| moddir.join(s)).collect()
}
