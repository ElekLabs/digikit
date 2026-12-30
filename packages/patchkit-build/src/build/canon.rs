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
//! Sections that still look alike are told apart by who points at them (a static used twice by one function differs from two statics used
//! once each); only those get a new fingerprint, so a small edit changes the fingerprints of the sections that reach it and no others. The fingerprint is no copy of `patchkit objdiff`'s signature: that one pairs the items of two
//! objects by their normalized names (so a name is the identity of a target), this one must not depend on any name.
//!
//! Sections that still share a fingerprint are interchangeable when they are truly equal (same bytes, same links, for example two equal
//! tables, or two equal functions that call each other): an automorphism of the object takes one to the other, so whichever gets a name
//! first, the result is the same bytes. The tie is broken one section at a time (the one with the smallest path-free name, then the
//! first in the input), refining after each, so that every section ends with its own fingerprint and name.
//!
//! A tie that is not truly equal (two sections that look alike from what they hold and what they point at, though one is used where the
//! other is not) never fails the build. It is ordered the same way, by the leaf name of the section without its path, then the input
//! order, and [`Canonical::warning`] says so once for the object: such a tie can only make a move or a rename give the object another
//! file (and so re-key the tests that hold it), never hide a change. Whether two tied sections are truly equal is decided by swapping
//! them in the links (exact) and, for a ring of equal sections that no one swap fits, by telling either one apart and comparing the
//! refined prints of the whole graph (a necessary condition: an automorphism passes it, and a pair that passes it without being
//! equal only goes without the warning). That second test runs at most [`RING_CHECKS`] times for an object; after that a pair no swap fits
//! counts as not interchangeable (one warning too many at worst), so the time stays bounded however many sections are tied.

use super::elf::{PReloc, PSection, PSymbol, Proto, RelocTo};
use crate::error::*;
use dksharc::dko::Names;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};

/// Names the form this file makes; part of the source hash of a Rust object. Raise it with every change that changes the output.
pub const GENERATION: u32 = 2;

type Print = [u8; 32];

/// How many times an object may refine the whole graph to tell a ring of equal sections from sections that merely look alike.
const RING_CHECKS: usize = 64;

/// Section name prefixes by kind of storage; the part after one is the name the compiler gave the item.
const PREFIXES: [&str; 5] = [".text.", ".rodata.", ".data.rel.ro.", ".data.", ".bss."];

/// The order of the kinds in the image (as `cf::link` and the linker place them).
const KIND_ORDER: [&str; 4] = ["text", "rodata", "data", "bss"];

/// The object as the build writes it, with the names the compiler gave.
#[derive(Debug)]
pub struct Canonical {
    pub proto: Proto,
    pub names: Names,
    /// Set when the object has a tie that is not truly equal (see the module documentation): one line for the build to print.
    pub warning: Option<String>,
}

/// Sections that look alike but are not interchangeable, as `separate` found them: the first pair and how many ties there were.
#[derive(Default)]
struct Ties {
    pair: Option<(usize, usize)>,
    count: usize,
}

/// The target of a relocation, from the point of view of a section.
#[derive(Clone)]
enum Target {
    /// An undefined symbol, by name.
    Extern(String),
    /// A section, by index; the offset in it is the addend.
    Section(usize),
}

#[derive(Clone)]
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
#[derive(Clone)]
struct Graph {
    edges: Vec<Vec<Edge>>,
    /// The same links seen from the target: for each section, who points at it (source, offset, type, addend).
    incoming: Vec<Vec<(usize, u64, &'static str, i64)>>,
    prints: Vec<Print>,
}

impl Graph {
    fn new(proto: &Proto, crate_name: &str) -> Result<Graph> {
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
            let i = *index.get(r.section.as_str()).ok_or_else(|| {
                err!(
                    "a relocation at {:#x} of section {} that the object does not have",
                    r.offset,
                    r.section
                )
            })?;
            // a symbol of a section and the section itself are one target, the offset moving into the addend
            let (to, addend) = match &r.to {
                RelocTo::Section(n) => match index.get(n.as_str()) {
                    Some(&t) => (Target::Section(t), r.addend),
                    None => {
                        return Err(err!(
                            "the relocation at {:#x} of section {} points at section {n}, which the object does not have: the build keeps no \
                             section that is empty (size 0, such as the address of a static with no bytes) or not loaded",
                            r.offset,
                            r.section
                        ));
                    }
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
        let mut incoming = vec![vec![]; proto.sections.len()];
        for (i, es) in edges.iter().enumerate() {
            for e in es {
                if let Target::Section(t) = e.to {
                    incoming[t].push((i, e.offset, e.rtype, e.addend));
                }
            }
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
        Ok(Graph {
            edges,
            incoming,
            prints,
        })
    }

    fn classes(&self) -> usize {
        let mut v = self.prints.clone();
        v.sort();
        v.dedup();
        v.len()
    }

    /// What section `i` points at, by the print of each target.
    fn out_bytes(&self, i: usize) -> Vec<u8> {
        let mut buf = vec![];
        for e in &self.edges[i] {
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
        buf
    }

    /// Who points at section `i`, by the print of each source.
    fn in_bytes(&self, i: usize) -> Vec<u8> {
        let mut from: Vec<(Print, u64, &str, i64)> = self.incoming[i]
            .iter()
            .map(|&(s, o, t, a)| (self.prints[s], o, t, a))
            .collect();
        from.sort();
        let mut buf = vec![];
        for (p, o, t, a) in from {
            buf.extend_from_slice(&p);
            buf.extend_from_slice(&o.to_be_bytes());
            buf.extend_from_slice(t.as_bytes());
            buf.push(0);
            buf.extend_from_slice(&a.to_be_bytes());
        }
        buf
    }

    /// One round: each section's print takes in the prints of what it points at (with `back`, and of who points at it).
    fn round(&mut self, back: bool) {
        let next: Vec<Print> = (0..self.prints.len())
            .map(|i| {
                let back = if back { self.in_bytes(i) } else { vec![] };
                hash(&[&self.prints[i], &self.out_bytes(i), &back])
            })
            .collect();
        self.prints = next;
    }

    /// Rounds until a round tells no more sections apart.
    fn refine(&mut self, back: bool) {
        let mut n = self.classes();
        loop {
            self.round(back);
            let m = self.classes();
            if m == n {
                return;
            }
            n = m;
        }
    }

    fn tied(&self) -> Vec<bool> {
        let mut count: HashMap<Print, usize> = HashMap::new();
        for p in &self.prints {
            *count.entry(*p).or_default() += 1;
        }
        self.prints.iter().map(|p| count[p] > 1).collect()
    }

    /// Tell apart sections that look alike from what they point at, by who points at them (a static used twice by one function and
    /// two statics used once each). Only the sections that are tied change, so a section that has its own print keeps it.
    fn refine_ties(&mut self) {
        loop {
            let tied = self.tied();
            if !tied.contains(&true) {
                return;
            }
            let before = self.classes();
            let next: Vec<Print> = (0..self.prints.len())
                .map(|i| {
                    if tied[i] {
                        hash(&[&self.prints[i], &self.out_bytes(i), &self.in_bytes(i)])
                    } else {
                        self.prints[i]
                    }
                })
                .collect();
            self.prints = next;
            if self.classes() == before {
                return;
            }
        }
    }

    /// The prints of every section when `i` alone is told apart, refined both ways: the same for two sections that one automorphism of
    /// the links exchanges.
    fn individualised(&self, i: usize) -> Vec<Print> {
        let mut g = self.clone();
        g.prints[i] = hash(&[&g.prints[i], b"individual"]);
        g.refine(true);
        g.prints.sort();
        g.prints
    }

    /// The first of `others` that cannot take the place of `first`: whichever of two interchangeable sections gets a name first, the
    /// object has the same bytes. A section can when swapping the two is an automorphism of the links (two equal tables), or when
    /// telling either one apart gives the same prints everywhere (a ring of equal functions: a rotation takes one to the other).
    /// The second test refines the whole graph, so it runs at most `budget` times for an object, then a pair that no swap fits counts
    /// as not interchangeable (the warning is then possibly one too many, never one too few).
    fn not_interchangeable(
        &self,
        first: usize,
        others: &[usize],
        budget: &mut usize,
    ) -> Option<usize> {
        let mut told_apart: Option<Vec<Print>> = None;
        others.iter().copied().find(|&m| {
            if m == first || self.swappable(first, m) {
                return false;
            }
            if *budget < 2 {
                return true;
            }
            *budget -= 1;
            let own = told_apart.get_or_insert_with(|| {
                *budget -= 1;
                self.individualised(first)
            });
            *own != self.individualised(m)
        })
    }

    /// Is swapping `a` and `b` an automorphism of the links (every section points where it did, with `a` and `b` exchanged)?
    fn swappable(&self, a: usize, b: usize) -> bool {
        let swap = |i: usize| {
            if i == a {
                b
            } else if i == b {
                a
            } else {
                i
            }
        };
        let key = |e: &Edge, map: bool| {
            let to = match &e.to {
                Target::Extern(n) => (0, n.clone(), 0),
                Target::Section(t) => (1, String::new(), if map { swap(*t) } else { *t }),
            };
            (e.offset, e.rtype, e.addend, to)
        };
        let mut touched: Vec<usize> = vec![a, b];
        for t in [a, b] {
            touched.extend(self.incoming[t].iter().map(|x| x.0));
        }
        touched.sort();
        touched.dedup();
        touched.into_iter().all(|u| {
            let mut mine: Vec<_> = self.edges[u].iter().map(|e| key(e, true)).collect();
            let mut theirs: Vec<_> = self.edges[swap(u)].iter().map(|e| key(e, false)).collect();
            mine.sort();
            theirs.sort();
            mine == theirs
        })
    }

    /// Give every section its own print: the first of the smallest group of equal prints (by the path-free name, then the input order)
    /// is told apart from the rest, and the prints are refined again. A group whose members are not interchangeable is noted in the
    /// result and ordered the same way: it never stops the build.
    fn separate(&mut self, proto: &Proto) -> Ties {
        let mut ties = Ties::default();
        let mut budget = RING_CHECKS;
        let mut times = 0u32;
        loop {
            let mut count: HashMap<Print, usize> = HashMap::new();
            for p in &self.prints {
                *count.entry(*p).or_default() += 1;
            }
            let Some(group) = count.iter().filter(|(_, n)| **n > 1).map(|(p, _)| *p).min() else {
                return ties;
            };
            let members: Vec<usize> = (0..self.prints.len())
                .filter(|&i| self.prints[i] == group)
                .collect();
            let first = *members
                .iter()
                .min_by_key(|&&i| (leaf(&proto.sections[i].name), i))
                .expect("a group has members");
            if let Some(other) = self.not_interchangeable(first, &members, &mut budget) {
                ties.count += 1;
                ties.pair.get_or_insert((first, other));
            }
            times += 1;
            self.prints[first] = hash(&[&self.prints[first], b"separate", &times.to_be_bytes()]);
            self.refine(false);
            self.refine_ties();
        }
    }
}

/// The name of a section without crate and module path, for the tie-break only.
fn leaf(name: &str) -> String {
    patchkit_object::objdiff::norm_name(split_prefix(name).1)
}

/// A section as a person reads it: its kind, its demangled name with the module path, its size. A constant the compiler numbered has
/// no name to give, so the size and the first bytes stand for it.
fn readable(s: &PSection) -> String {
    let (prefix, tail) = split_prefix(&s.name);
    let name = patchkit_object::objdiff::full_name(tail);
    let head: String = s.data.iter().take(8).map(|b| format!("{b:02x}")).collect();
    format!("{prefix}{name} ({} bytes, starts {head})", s.size)
}

/// The one line for an object with ties that are not truly equal.
fn tie_warning(object: &str, a: &PSection, b: &PSection, count: usize) -> String {
    format!(
        "the object of crate {object} has {count} tie(s) between sections with the same content and the same links that are not \
         interchangeable, for example {} and {}: they are ordered by their names without the module path, so a move or a rename of \
         one of them may give the object another file (and so re-key the tests that hold it); no change is hidden",
        readable(a),
        readable(b)
    )
}

impl Canonical {
    /// The canonical form of the object `proto`, made from the crate `crate_name`, and the compiler's names for it. The crate's name is part
    /// of every fingerprint, so two objects of two crates never give one name to two items (a package and its part are linked into one).
    pub fn of(proto: Proto, crate_name: &str) -> Result<Canonical> {
        let mut graph = Graph::new(&proto, crate_name)?;
        let rank = |s: &PSection| {
            KIND_ORDER
                .iter()
                .position(|k| *k == s.kind)
                .ok_or_else(|| err!("section {} has the unknown kind {:?}", s.name, s.kind))
        };
        let ranks = proto
            .sections
            .iter()
            .map(rank)
            .collect::<Result<Vec<usize>>>()?;
        graph.refine(false);
        graph.refine_ties();
        let ties = graph.separate(&proto);
        let warning = ties.pair.map(|(a, b)| {
            tie_warning(
                crate_name,
                &proto.sections[a],
                &proto.sections[b],
                ties.count,
            )
        });

        let mut order: Vec<usize> = (0..proto.sections.len()).collect();
        // the strictest alignment first inside a kind, so that the padding between sections stays small
        order.sort_by_key(|&i| {
            (
                ranks[i],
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

        let mut relocs: Vec<(usize, PReloc)> = vec![];
        for r in &proto.relocs {
            // every section a relocation names is in the object (`Graph::new` checked)
            let of_section = |n: &str| {
                by_old.get(n).copied().ok_or_else(|| {
                    err!(
                        "section {n}, named by a relocation of {}, is not in the object",
                        r.section
                    )
                })
            };
            let i = of_section(&r.section)?;
            let (to, addend) = match &r.to {
                RelocTo::Section(n) => {
                    (RelocTo::Section(new_name[of_section(n)?].clone()), r.addend)
                }
                RelocTo::Symbol(n) => match dropped.get(n.as_str()) {
                    Some(&(t, v)) => (RelocTo::Section(new_name[t].clone()), r.addend + v as i64),
                    None => (RelocTo::Symbol(n.clone()), r.addend),
                },
            };
            relocs.push((
                i,
                PReloc {
                    section: new_name[i].clone(),
                    to,
                    addend,
                    ..r.clone()
                },
            ));
        }
        relocs.sort_by_key(|(i, r)| (position[new_name[*i].as_str()], r.offset, r.rtype, r.addend));
        Ok(Canonical {
            proto: Proto {
                sections,
                symbols,
                relocs: relocs.into_iter().map(|(_, r)| r).collect(),
            },
            names: Names::new(section_names),
            warning,
        })
    }
}

#[cfg(test)]
mod tests;
