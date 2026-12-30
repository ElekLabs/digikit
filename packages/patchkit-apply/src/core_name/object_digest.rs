//! `ObjectDigest`: a hash of one object's content that no name, section order or version word changes. A Rust object names its sections by
//! their content, so a change of one renames it: the digest follows the relocations instead of the names.

use patchkit_object::dko::{Dko, DkoSection};
use sha2::{Digest, Sha256};
use std::collections::HashMap;

/// Rounds of following the relocations: each round tells apart sections that differ one step further away. A change of bytes anywhere shows in
/// the first round, whatever this is.
const ROUNDS: usize = 16;

pub type Print = [u8; 32];

/// The one symbol of the resident core that a release changes (`runtime/core/src/rs/src/build_identity.rs`): its bytes are not hashed.
pub const IDENTITY: &str = "DKRT_IDENTITY";
fn hash(parts: &[&[u8]]) -> Print {
    let mut h = Sha256::new();
    for p in parts {
        h.update((p.len() as u64).to_be_bytes());
        h.update(p);
    }
    h.finalize().into()
}

/// The name of a section or symbol, empty when the compiler made it up (`.text.@<hash of the content>`).
fn kept(name: &str) -> &str {
    if name.contains(".@") { "" } else { name }
}

/// What a section holds by itself.
fn own(obj: &Dko, s: &DkoSection) -> Print {
    let mut bytes: Vec<u8> = (0..s.hex.len() / 2)
        .map(|i| u8::from_str_radix(&s.hex[2 * i..2 * i + 2], 16).unwrap_or(0))
        .collect();
    let identity = obj.symbols.iter().filter(|y| y.name == IDENTITY);
    for y in identity.filter(|y| y.section.as_deref() == Some(&s.name)) {
        let at = (y.value as usize).min(bytes.len());
        let end = (at + y.size as usize).min(bytes.len());
        bytes[at..end].fill(0);
    }
    let mut names: Vec<String> = obj
        .symbols
        .iter()
        .filter(|y| y.section.as_deref() == Some(&s.name) && !kept(&y.name).is_empty())
        .map(|y| format!("{} {} {}", y.name, y.value, y.global))
        .collect();
    names.sort();
    hash(&[
        kept(&s.name).as_bytes(),
        s.kind.as_bytes(),
        &s.align.to_be_bytes(),
        &s.size.to_be_bytes(),
        &bytes,
        names.join("\n").as_bytes(),
    ])
}

/// A relocation of a section: offset, type, addend and the target, a section of the same object or a name outside it.
type Link<'a> = (u64, &'a str, i64, Result<usize, &'a str>);

/// The digest of `obj`. `stock` gives the address of a name outside it when the firmware defines it: a port that names another site is
/// another core.
pub fn digest(obj: &Dko, stock: &dyn Fn(&str) -> Option<u64>) -> Print {
    let index: HashMap<&str, usize> = obj
        .sections
        .iter()
        .enumerate()
        .map(|(i, s)| (s.name.as_str(), i))
        .collect();
    let defined: HashMap<&str, (usize, u64)> = obj
        .symbols
        .iter()
        .filter_map(|y| {
            let at = *index.get(y.section.as_deref()?)?;
            Some((y.name.as_str(), (at, y.value)))
        })
        .collect();
    let mut links: Vec<Vec<Link>> = vec![vec![]; obj.sections.len()];
    for r in &obj.relocs {
        let Some(&from) = index.get(r.section.as_str()) else {
            continue;
        };
        let (addend, to) = match (index.get(r.symbol.as_str()), defined.get(r.symbol.as_str())) {
            (Some(&to), _) => (r.addend, Ok(to)),
            (None, Some(&(to, value))) => (r.addend + value as i64, Ok(to)),
            (None, None) => (r.addend, Err(r.symbol.as_str())),
        };
        links[from].push((r.offset, &r.rtype, addend, to));
    }
    for l in &mut links {
        l.sort_by_key(|k| (k.0, k.2));
    }
    let base: Vec<Print> = obj.sections.iter().map(|s| own(obj, s)).collect();
    let mut prints = base.clone();
    for _ in 0..ROUNDS {
        prints = base
            .iter()
            .zip(&links)
            .map(|(own, links)| {
                let mut h = Sha256::new();
                h.update(own);
                for (offset, rtype, addend, to) in links {
                    h.update(offset.to_be_bytes());
                    h.update(hash(&[rtype.as_bytes()]));
                    h.update(addend.to_be_bytes());
                    h.update(match to {
                        Ok(section) => prints[*section],
                        Err(name) => match stock(name) {
                            Some(at) => hash(&[b"stock", name.as_bytes(), &at.to_be_bytes()]),
                            None => hash(&[b"extern", name.as_bytes()]),
                        },
                    });
                }
                h.finalize().into()
            })
            .collect();
    }
    prints.sort();
    hash(&[obj.arch.as_bytes(), &prints.concat()])
}

#[cfg(test)]
mod tests;
