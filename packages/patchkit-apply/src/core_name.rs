//! `CoreName`: what a flashed core is, by content. It is the digest of what the release's standard `device` patch set flashes on a stock
//! firmware: every site that it writes, with the address and bytes, the DSP image, and the content of its objects. A place in our own new
//! memory is written as the symbol it names, because a release moves the runtime's functions (its identity record changes and the sections
//! are ordered by content); a stock address is in the digest. No version word is. The image that patchkit makes holds the name in the
//! identity record of its core (`DKRT_IDENTITY`), and a system package lists the names of the cores it runs on.
//!
//! The name is the release's, not the image's: a user's modules and options, or the emulator's patch set, do not change it.

use crate::apply::{self, Options, PlanWrite};
use patchkit_firmware::error::*;
use patchkit_firmware::firmware::Firmware;
use patchkit_firmware::port::Registry;
use patchkit_module::module::Library;
use patchkit_module::resident::closure;
use patchkit_object::object_digest::digest;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

pub use patchkit_object::object_digest::IDENTITY;

pub type CoreName = [u8; 8];

/// Where the name lies in the identity record (`BuildIdentity`): after the version and the service ABI.
pub const NAME_AT: usize = 8;
/// Where `BuiltFrom` lies in it, after the name.
pub const BUILT_AT: usize = 16;

/// The name as the lists and messages write it.
pub fn text(name: CoreName) -> String {
    name.iter().map(|b| format!("{b:02x}")).collect()
}

/// The name of the core that the release in `lib` flashes on the stock firmware `stock`. A library that does not hold the release's
/// `device` set with the runtime has no name: an error.
pub fn of(stock: &[u8], reg: &Registry, lib: &Library) -> Result<CoreName> {
    let fw = Firmware::parse(stock)?;
    let port = reg
        .find(&fw.syx_sha256)
        .ok_or_else(|| err!("no port for firmware {}", fw.syx_sha256))?;
    let dev = port.port.device.clone();
    let info = patchkit_firmware::devdata::by_short(&dev)
        .ok_or_else(|| err!("the core's name: {dev} has no device file"))?;
    let ids = closure(lib, info, info.patch_set("device")?)
        .map_err(|e| err!("the core's name: {dev}'s `device` patch set: {e}"))?;
    if !ids.iter().any(|id| id == "core/runtime") {
        return Err(err!(
            "the core's name: {dev}'s `device` patch set holds no core/runtime"
        ));
    }
    let options = Options {
        record: false,
        flash_cap: false,
        core_name: false,
    };
    let applied = apply::apply_with(stock, reg, lib, &ids, options)?;

    let mut hash = Sha256::new();
    let mut part = |bytes: &[u8]| {
        hash.update((bytes.len() as u64).to_be_bytes());
        hash.update(bytes);
    };
    for line in written(&applied, fw.main().map_or(0, |m| m.data.len()))? {
        part(&line);
    }
    // the DSP code is not reordered by a release: whole
    if let Some(dsp) = Firmware::parse(&applied.syx)?.dsp() {
        part(&dsp.data);
    }
    let stock_address = |name: &str| port.anchor(name).map(apply::anchor_value);
    let mut objects = vec![];
    for id in &ids {
        let m = lib.get(id).ok_or_else(|| err!("no module {id}"))?;
        for (o, dko) in m.manifest.object.iter().zip(&m.objects) {
            if o.devices.is_empty() || o.devices.contains(&dev) {
                objects.push(digest(dko, &|symbol| {
                    stock_address(o.externs.get(symbol).map_or(symbol, String::as_str))
                }));
            }
        }
    }
    objects.sort();
    part(&objects.concat());
    Ok(hash.finalize()[..8]
        .try_into()
        .expect("a sha256 has eight bytes"))
}

/// One line for each write outside the objects: its kind, place, owner and bytes.
fn written(applied: &apply::Applied, stock_len: usize) -> Result<Vec<Vec<u8>>> {
    let image = Firmware::parse(&applied.syx)?;
    let main = image
        .main()
        .ok_or_else(|| err!("the image has no MAIN OS"))?;
    let base = u64::from(main.dest);
    let segments =
        dkpatchrecord::chain::read_segments(&main.data, base).map_err(|e| err!("{e}"))?;
    let bytes_at = |addr: u64, len: usize| -> Option<&[u8]> {
        if let Some(at) = addr.checked_sub(base).map(|at| at as usize)
            && at < stock_len
        {
            return main.data.get(at..at + len);
        }
        segments.iter().find_map(|(dest, payload, _)| {
            let at = addr.checked_sub(*dest)? as usize;
            payload.get(at..(at + len).min(payload.len()))
        })
    };

    // the plan names a symbol with its module's version (`id@version:name`)
    let mut symbols: BTreeMap<u64, &str> = BTreeMap::new();
    for (name, at) in &applied.plan.symbols {
        if let Some((_, symbol)) = name.split_once(':') {
            symbols.entry(*at).or_insert(symbol);
        }
    }
    let placed: Vec<&PlanWrite> = applied
        .plan
        .writes
        .iter()
        .filter(|w| w.cpu == apply::CF && w.kind == "place")
        .collect();
    // what a word names: a symbol, a byte of a placed thing that is no object, or else itself
    let name_of = |word: u32| -> Option<String> {
        let at = u64::from(word);
        let chunk = placed
            .iter()
            .find(|w| w.addr <= at && at < w.addr + w.len)?;
        symbols.get(&at).map(|s| s.to_string()).or_else(|| {
            (!chunk.what.starts_with("object in "))
                .then(|| format!("{}+{}", chunk.what, at - chunk.addr))
        })
    };
    let symbolic = |bytes: &[u8]| -> Vec<u8> {
        let mut out = vec![];
        let mut at = 0;
        while at < bytes.len() {
            let name = bytes
                .get(at..at + 4)
                .and_then(|w| name_of(u32::from_be_bytes([w[0], w[1], w[2], w[3]])));
            match name {
                Some(name) => {
                    out.extend_from_slice(format!("<{name}>").as_bytes());
                    at += 4;
                }
                None => {
                    out.extend_from_slice(&bytes[at..(at + 2).min(bytes.len())]);
                    at += 2;
                }
            }
        }
        out
    };

    let mut lines: Vec<Vec<u8>> = vec![];
    for w in &applied.plan.writes {
        if w.cpu != apply::CF || w.kind == "record" || w.what.starts_with("object in ") {
            continue;
        }
        // a place in new memory moves with the objects: only its content counts
        let at = if w.kind == "patch" { w.addr } else { 0 };
        let owner = w.owner.split('@').next().unwrap_or_default();
        let mut line = format!("{} {at:#x} {owner} {}\n", w.kind, w.what).into_bytes();
        let bytes = bytes_at(w.addr, w.len as usize)
            .ok_or_else(|| err!("{}: the image has no bytes at {:#x}", w.what, w.addr))?;
        line.extend(symbolic(bytes));
        lines.push(line);
    }
    lines.sort();
    Ok(lines)
}
