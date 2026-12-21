//! The canonical form of a Rust object: the order of its sections and the names the compiler made up.
//!
//! The compiler names every function and static after its crate and module path (`_RNv..4rows3foo`) and numbers its constants in the order
//! it meets them (`.rodata.global.2b`). Move a function to another module or rename it and those names and that order change, though the
//! code is the same, so the object, the packed file and every key that holds them change with it. [`Canonical::of`] removes what the
//! path and the numbering put in:
//!
//! - **Names.** A section whose name is the compiler's (a mangled path, `global.N`, `anon.N`, `.L...`) gets a name made of the content:
//!   `.text.@<16 hex digits of the section's fingerprint>`. A local symbol with a mangled name is dropped and the relocations that name it
//!   point at its section instead (with the symbol's offset in the addend): whether the compiler wrote a call to a function through its
//!   symbol or through its section depends on which crate the caller is in, and the target is the same. Every name that is not the
//!   compiler's stays exactly as it is: exports, `#[no_mangle]` and C and assembly symbols, undefined symbols, and sections named after
//!   a symbol (`.text.dk_machine_add`, `.bss.DKRT_ASSIGN`). The compiler's section names go to [`Names`], the sidecar of the object, for
//!   the readers that show names.
//! - **Order.** Sections are placed by kind (text, rodata, data, bss, as the linker needs them), then the strictest alignment first (the
//!   padding between sections stays small), then by fingerprint.
//!
//! The fingerprint of a section is a hash of its kind, alignment, size and bytes, the names it keeps, and its relocations (offset, type,
//! addend and the target: an undefined symbol by name, a section by its own fingerprint plus the offset into it). The fingerprints of what
//! a section points at are part of its own, round by round, until no round tells two sections apart that the last one did not
//! (colour refinement). That makes the fingerprint independent of every name and of the order the compiler listed things in, and gives
//! the same result for a cycle of calls as for a chain.
//!
//! Sections that still share a fingerprint are interchangeable (same bytes, same links, for example two equal tables, or two equal
//! functions that call each other): swapping them is an automorphism of the object, so whichever gets a name first, the result is the same bytes.
//! The tie is broken one section at a time (the one with the smallest path-free name, then the first in the input), refining after each, so
//! that every section ends with its own fingerprint and name. Two sections that colour refinement cannot tell apart but that are not
//! interchangeable (a zeroed static used by one function twice and by another once, say) are told apart by that same rule; the order is
//! then the compiler's, so the file may differ from another build of the same code, never wrongly.

use super::elf::{PReloc, PSection, PSymbol, Proto, RelocTo};
use dksharc::dko::Names;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};

/// Names the form this file makes; part of the source hash of a Rust object. Raise it with every change that changes the output.
pub const GENERATION: u32 = 1;

type Print = [u8; 32];

/// Section name prefixes by kind of storage; the part after one is the name the compiler gave the item.
const PREFIXES: [&str; 5] = [".text.", ".rodata.", ".data.rel.ro.", ".data.", ".bss."];

/// The order of the kinds in the image (as `cf::link` and the linker place them).
const KIND_ORDER: [&str; 4] = ["text", "rodata", "data", "bss"];

/// The object as the build writes it, with the names the compiler gave.
pub struct Canonical {
    pub proto: Proto,
    pub names: Names,
}

/// The target of a relocation, from the point of view of a section.
enum Target {
    /// An undefined symbol, by name.
    Extern(String),
    /// A section, by index; the offset in it is the addend.
    Section(usize),
}

struct Edge {
    offset: u64,
    rtype: &'static str,
    addend: i64,
    to: Target,
}

fn split_prefix(name: &str) -> (&str, &str) {
    for p in PREFIXES {
        if let Some(rest) = name.strip_prefix(p) {
            return (p, rest);
        }
    }
    ("", name)
}

/// A section the compiler named: its mangled path, or a constant it numbered.
fn compiler_named_section(name: &str) -> bool {
    let (_, tail) = split_prefix(name);
    ["_R", "_ZN", "global.", "anon.", ".L"]
        .iter()
        .any(|p| tail.starts_with(p))
}

/// A local symbol the compiler named.
fn compiler_named_symbol(s: &PSymbol) -> bool {
    !s.global && s.section.is_some() && ["_R", "_ZN", ".L"].iter().any(|p| s.name.starts_with(p))
}

fn hash(parts: &[&[u8]]) -> Print {
    let mut h = Sha256::new();
    for p in parts {
        h.update((p.len() as u32).to_be_bytes());
        h.update(p);
    }
    h.finalize().into()
}

fn hex16(p: &Print) -> String {
    p[..8].iter().map(|b| format!("{b:02x}")).collect()
}

/// The sections and their links, as the fingerprints see them.
struct Graph {
    edges: Vec<Vec<Edge>>,
    prints: Vec<Print>,
}

impl Graph {
    fn new(proto: &Proto, crate_name: &str) -> Graph {
        let index: HashMap<&str, usize> = proto
            .sections
            .iter()
            .enumerate()
            .map(|(i, s)| (s.name.as_str(), i))
            .collect();
        // the later symbol of a name wins, as in the linker
        let defined: HashMap<&str, (usize, u64)> = proto
            .symbols
            .iter()
            .filter_map(|s| {
                Some((
                    s.name.as_str(),
                    (*index.get(s.section.as_deref()?)?, s.value),
                ))
            })
            .collect();
        let mut kept: Vec<Vec<(&str, u64, bool)>> = vec![vec![]; proto.sections.len()];
        for s in proto.symbols.iter().filter(|s| !compiler_named_symbol(s)) {
            if let Some(&i) = s.section.as_deref().and_then(|n| index.get(n)) {
                kept[i].push((&s.name, s.value, s.global));
            }
        }
        let mut edges: Vec<Vec<Edge>> = proto.sections.iter().map(|_| vec![]).collect();
        for r in &proto.relocs {
            let Some(&i) = index.get(r.section.as_str()) else {
                continue;
            };
            // a symbol of a section and the section itself are one target, the offset moving into the addend
            let (to, addend) = match &r.to {
                RelocTo::Section(n) => match index.get(n.as_str()) {
                    Some(&t) => (Target::Section(t), r.addend),
                    None => continue,
                },
                RelocTo::Symbol(n) => match defined.get(n.as_str()) {
                    Some(&(t, v)) => (Target::Section(t), r.addend + v as i64),
                    None => (Target::Extern(n.clone()), r.addend),
                },
            };
            edges[i].push(Edge {
                offset: r.offset,
                rtype: r.rtype,
                addend,
                to,
            });
        }
        for e in &mut edges {
            e.sort_by(|a, b| (a.offset, a.rtype, a.addend).cmp(&(b.offset, b.rtype, b.addend)));
        }
        let prints = proto
            .sections
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let mut own = std::mem::take(&mut kept[i]);
                own.sort();
                let mut sym = vec![];
                for (n, v, g) in own {
                    sym.extend_from_slice(&hash(&[n.as_bytes(), &v.to_be_bytes(), &[g as u8]]));
                }
                let name: &[u8] = if compiler_named_section(&s.name) {
                    b""
                } else {
                    s.name.as_bytes()
                };
                hash(&[
                    crate_name.as_bytes(),
                    s.kind.as_bytes(),
                    &s.align.to_be_bytes(),
                    &s.size.to_be_bytes(),
                    &s.data,
                    name,
                    &sym,
                ])
            })
            .collect();
        Graph { edges, prints }
    }

    fn classes(&self) -> usize {
        let mut v = self.prints.clone();
        v.sort();
        v.dedup();
        v.len()
    }

    /// One round: each section's print takes in the prints of what it points at.
    fn round(&mut self) {
        let next: Vec<Print> = self
            .edges
            .iter()
            .enumerate()
            .map(|(i, edges)| {
                let mut buf = vec![];
                for e in edges {
                    buf.extend_from_slice(&e.offset.to_be_bytes());
                    buf.extend_from_slice(e.rtype.as_bytes());
                    buf.push(0);
                    buf.extend_from_slice(&e.addend.to_be_bytes());
                    match &e.to {
                        Target::Extern(n) => {
                            buf.push(0);
                            buf.extend_from_slice(&(n.len() as u32).to_be_bytes());
                            buf.extend_from_slice(n.as_bytes());
                        }
                        Target::Section(t) => {
                            buf.push(1);
                            buf.extend_from_slice(&self.prints[*t]);
                        }
                    }
                }
                hash(&[&self.prints[i], &buf])
            })
            .collect();
        self.prints = next;
    }

    /// Rounds until a round tells no more sections apart.
    fn refine(&mut self) {
        let mut n = self.classes();
        loop {
            self.round();
            let m = self.classes();
            if m == n {
                return;
            }
            n = m;
        }
    }

    /// Give every section its own print: the first of the smallest group of equal prints (by the path-free name, then the input order)
    /// is told apart from the rest, and the prints are refined again.
    fn separate(&mut self, proto: &Proto) {
        let mut times = 0u32;
        loop {
            let mut count: HashMap<Print, usize> = HashMap::new();
            for p in &self.prints {
                *count.entry(*p).or_default() += 1;
            }
            let Some(group) = count.iter().filter(|(_, n)| **n > 1).map(|(p, _)| *p).min() else {
                return;
            };
            let first = (0..self.prints.len())
                .filter(|&i| self.prints[i] == group)
                .min_by_key(|&i| (leaf(&proto.sections[i].name), i))
                .expect("a group has members");
            times += 1;
            self.prints[first] = hash(&[&self.prints[first], b"separate", &times.to_be_bytes()]);
            self.refine();
        }
    }
}

/// The name of a section without crate and module path, for the tie-break only.
fn leaf(name: &str) -> String {
    patchkit_object::objdiff::norm_name(split_prefix(name).1)
}

impl Canonical {
    /// The canonical form of the object `proto`, made from the crate `crate_name`, and the compiler's names for it. The crate's name is part
    /// of every fingerprint, so two objects of two crates never give one name to two items (a package and its part are linked into one).
    pub fn of(proto: Proto, crate_name: &str) -> Canonical {
        let mut graph = Graph::new(&proto, crate_name);
        graph.refine();
        graph.separate(&proto);

        let rank = |s: &PSection| KIND_ORDER.iter().position(|k| *k == s.kind).unwrap_or(9);
        let mut order: Vec<usize> = (0..proto.sections.len()).collect();
        // the strictest alignment first inside a kind, so that the padding between sections stays small
        order.sort_by_key(|&i| {
            (
                rank(&proto.sections[i]),
                std::cmp::Reverse(proto.sections[i].align),
                graph.prints[i],
            )
        });

        let mut new_name: Vec<String> = vec![String::new(); proto.sections.len()];
        let mut sections = vec![];
        let mut section_names = BTreeMap::new();
        for &i in &order {
            let mut s = proto.sections[i].clone();
            if compiler_named_section(&s.name) {
                let renamed = format!("{}@{}", split_prefix(&s.name).0, hex16(&graph.prints[i]));
                // 64 bits of a SHA-256: two sections of one object sharing them is a chance of about 1e-13, and would break the layout
                assert!(
                    section_names
                        .insert(renamed.clone(), s.name.clone())
                        .is_none(),
                    "two sections have the fingerprint of {renamed}"
                );
                s.name = renamed;
            }
            new_name[i] = s.name.clone();
            sections.push(s);
        }
        let by_old: HashMap<&str, usize> = proto
            .sections
            .iter()
            .enumerate()
            .map(|(i, s)| (s.name.as_str(), i))
            .collect();
        let position: HashMap<&str, usize> = sections
            .iter()
            .enumerate()
            .map(|(k, s)| (s.name.as_str(), k))
            .collect();

        // the compiler-named local symbols: dropped, their relocations go to the section (the later one of a name wins, as in the linker)
        let mut dropped: HashMap<&str, (usize, u64)> = HashMap::new();
        let mut symbols: Vec<PSymbol> = vec![];
        for s in &proto.symbols {
            let at = s.section.as_deref().and_then(|n| by_old.get(n));
            if compiler_named_symbol(s) {
                if let Some(&i) = at {
                    dropped.insert(s.name.as_str(), (i, s.value));
                }
                continue;
            }
            let mut s = s.clone();
            if let Some(&i) = at {
                s.section = Some(new_name[i].clone());
            }
            symbols.push(s);
        }
        symbols.sort_by(|a, b| (&a.name, &a.section, a.value).cmp(&(&b.name, &b.section, b.value)));

        let mut relocs: Vec<(usize, PReloc)> = proto
            .relocs
            .iter()
            .filter_map(|r| {
                let i = *by_old.get(r.section.as_str())?;
                let (to, addend) = match &r.to {
                    RelocTo::Section(n) => (
                        RelocTo::Section(new_name[*by_old.get(n.as_str())?].clone()),
                        r.addend,
                    ),
                    RelocTo::Symbol(n) => match dropped.get(n.as_str()) {
                        Some(&(t, v)) => {
                            (RelocTo::Section(new_name[t].clone()), r.addend + v as i64)
                        }
                        None => (RelocTo::Symbol(n.clone()), r.addend),
                    },
                };
                Some((
                    i,
                    PReloc {
                        section: new_name[i].clone(),
                        to,
                        addend,
                        ..r.clone()
                    },
                ))
            })
            .collect();
        relocs.sort_by_key(|(i, r)| (position[new_name[*i].as_str()], r.offset, r.rtype, r.addend));
        Canonical {
            proto: Proto {
                sections,
                symbols,
                relocs: relocs.into_iter().map(|(_, r)| r).collect(),
            },
            names: Names::new(section_names),
        }
    }
}

#[cfg(test)]
mod tests;
