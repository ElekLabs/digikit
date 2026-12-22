//! The system package's shared object: the compiler helpers (`__muldi3`, `__udivdi3`, ...) that its parts use, each defined once.
//!
//! A part of the system package (`[package_part]`) leaves every helper undefined ([`super::cf::Role::PackagePart`]); `[package_shared]` of a
//! module.toml lists the part objects as its sources, and its object is the ColdFire libgcc members that those parts leave undefined, as global
//! symbols. `patchkit syspkg build` links it like a part, with no toolchain: the parts and the package are committed objects, and so is this one.
//! This file is the one place that computes the union of what the parts need.

use super::cf::{Role, nm};
use super::elf;
use super::toolchain::{self as tc, Env, TempDir};
use crate::dko::{Dko, Provenance};
use crate::error::*;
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

/// The `source_sha256` of the shared object: the sources hashes of its parts (their committed sidecars) and the toolchain record. The
/// object is a function of those and of the libgcc, which the toolchain record names.
pub fn source_hash(env: &Env, parts: &[PathBuf]) -> Result<String> {
    let mut h = Sha256::new();
    for p in parts {
        let have =
            Provenance::read(p).ok_or_else(|| err!("{}: no provenance sidecar", p.display()))?;
        h.update(have.source_sha256.as_bytes());
        h.update([0u8]);
    }
    h.update(env.toolchain_id()?.as_bytes());
    Ok(hex(&h.finalize()))
}

fn hex(b: &[u8]) -> String {
    crate::error::hex(b)
}

/// Build the shared object of the part objects `parts`.
pub fn build(env: &Env, parts: &[PathBuf]) -> Result<Dko> {
    let objects = parts
        .iter()
        .map(|p| {
            let text = crate::dko::read_object(p)?;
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
    super::cf::dko_from_proto(&proto, toolchain)
}

#[cfg(test)]
mod tests;

/// Where the part objects of the shared object are (relative to the module directory); the paths a [`build`] reads.
pub fn part_paths(moddir: &Path, sources: &[String]) -> Vec<PathBuf> {
    sources.iter().map(|s| moddir.join(s)).collect()
}
