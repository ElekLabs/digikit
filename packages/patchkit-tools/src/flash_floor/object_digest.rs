//! `ObjectDigest`: a hash of one object's content that no name, section order or version word changes. A Rust object names its sections by
//! their content, so a new version number renames them: the digest follows the relocations instead of the names.

use patchkit::dko::{Dko, DkoSection};
use sha2::{Digest, Sha256};
use std::collections::HashMap;

/// Rounds of following the relocations: each round tells apart sections that differ one step further away. A change of bytes anywhere shows in
/// the first round, whatever this is.
const ROUNDS: usize = 16;

type Print = [u8; 32];

/// The words of a build that say which version it is: each is replaced by zeros wherever it stands at an even offset of a section.
pub(super) struct VersionWords(Vec<Vec<u8>>);

impl VersionWords {
    /// `version` as the runtime packs it, and the service ABI fingerprint when known. The code holds a 0.x version as a 16-bit word, too.
    pub(super) fn new(version: u32, svc_abi: Option<u32>) -> VersionWords {
        let mut words = vec![version.to_be_bytes().to_vec()];
        words.extend(svc_abi.map(|a| a.to_be_bytes().to_vec()));
        if version >> 16 == 0 {
            words.push((version as u16).to_be_bytes().to_vec());
        }
        VersionWords(words)
    }

    fn mask(&self, bytes: &mut [u8]) {
        for word in &self.0 {
            let mut at = 0;
            while at + word.len() <= bytes.len() {
                if bytes[at..at + word.len()] == word[..] {
                    bytes[at..at + word.len()].fill(0);
                }
                at += 2;
            }
        }
    }
}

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
fn own(obj: &Dko, s: &DkoSection, words: &VersionWords) -> Print {
    let mut bytes: Vec<u8> = (0..s.hex.len() / 2)
        .map(|i| u8::from_str_radix(&s.hex[2 * i..2 * i + 2], 16).unwrap_or(0))
        .collect();
    words.mask(&mut bytes);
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

/// The digest of `obj`.
pub(super) fn digest(obj: &Dko, words: &VersionWords) -> Print {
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
    // per section: offset, type, addend, and the target: a section of this object, or a name outside it
    let mut links: Vec<Vec<(u64, &str, i64, Result<usize, &str>)>> =
        vec![vec![]; obj.sections.len()];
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
    let base: Vec<Print> = obj.sections.iter().map(|s| own(obj, s, words)).collect();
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
                        Err(name) => hash(&[b"extern", name.as_bytes()]),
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
