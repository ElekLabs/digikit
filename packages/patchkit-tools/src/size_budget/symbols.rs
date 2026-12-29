//! The sizes by symbol of the objects of one item: what says which code made it grow.

use patchkit::dko::{Dko, DkoSection, Names};
use std::collections::BTreeMap;

/// Which sections of an object an item counts.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sections {
    /// Code and initialised data: what the image carries.
    Image,
    Bss,
    /// Initialised and constant data.
    Data,
    All,
}

impl Sections {
    fn takes(self, s: &DkoSection) -> bool {
        match self {
            Sections::Image => s.kind != "bss",
            Sections::Bss => s.kind == "bss",
            Sections::Data => s.kind == "data",
            Sections::All => true,
        }
    }
}

/// A table of bytes by symbol, filled from several objects.
#[derive(Default)]
pub struct Symbols(BTreeMap<String, i64>);

impl Symbols {
    /// Add the object text `text`, shown with the names sidecar `names` when it has one. `unit` names the object where a section has no
    /// symbol of its own (C and assembly objects without function sections).
    pub fn add(
        &mut self,
        text: &str,
        names: Option<&str>,
        unit: &str,
        take: Sections,
    ) -> Result<(), String> {
        let mut o = Dko::parse(text).map_err(|e| e.to_string())?;
        if let Some(n) = names.and_then(|t| Names::parse(t).ok()) {
            o = o.named(&n);
        }
        for s in o.sections.iter().filter(|s| take.takes(s) && s.size > 0) {
            let mut at: Vec<_> = o
                .symbols
                .iter()
                .filter(|y| y.section.as_deref() == Some(s.name.as_str()))
                .filter(|y| !y.name.starts_with(".sec.") && !y.name.starts_with(".L"))
                .collect();
            at.sort_by_key(|y| y.value);
            let size = i64::from(s.size);
            let mut counted = 0;
            // SHARC+ symbol values count parcels, not bytes: such a section is one entry
            if o.arch == "cf" {
                for (i, y) in at.iter().enumerate() {
                    let next = at.get(i + 1).map_or(u64::from(s.size), |n| n.value);
                    let n = if y.size > 0 {
                        y.size
                    } else {
                        next.saturating_sub(y.value)
                    };
                    let n = (n as i64).min(size - counted);
                    if n > 0 {
                        *self.0.entry(label(&y.name, unit)).or_default() += n;
                        counted += n;
                    }
                }
            }
            if size > counted {
                let rest = if counted == 0 {
                    label(&s.name, unit)
                } else {
                    format!("{unit}: {} (no symbol)", s.name)
                };
                *self.0.entry(rest).or_default() += size - counted;
            }
        }
        Ok(())
    }

    pub fn total(&self) -> i64 {
        self.0.values().sum()
    }

    /// The `n` largest, biggest first.
    pub fn largest(&self, n: usize) -> Vec<(String, i64)> {
        top(self.0.iter().map(|(k, v)| (k.clone(), *v)).collect(), n)
    }

    /// The `n` largest growths from `before` to `self`.
    pub fn growths(&self, before: &Symbols, n: usize) -> Vec<(String, i64)> {
        top(
            self.0
                .iter()
                .map(|(k, v)| (k.clone(), v - before.0.get(k).copied().unwrap_or(0)))
                .filter(|(_, d)| *d > 0)
                .collect(),
            n,
        )
    }
}

fn top(mut v: Vec<(String, i64)>, n: usize) -> Vec<(String, i64)> {
    v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    v.truncate(n);
    v
}

/// A readable name: Rust symbols demangled without their hashes, a section without its kind prefix.
fn label(name: &str, unit: &str) -> String {
    let n = [".text.", ".data.", ".rodata.", ".bss."]
        .iter()
        .find_map(|p| name.strip_prefix(p))
        .unwrap_or(name);
    if n.starts_with("_R") {
        return format!("{:#}", rustc_demangle::demangle(n));
    }
    // compiler constants and canonical names change with any edit: one entry per object
    if n.starts_with('@') || n.starts_with("anon.") || n.starts_with("global.") {
        return format!("{unit}: constants and unnamed");
    }
    if n.starts_with('.') || n.starts_with("seg_") {
        return format!("{unit}: {n}");
    }
    n.to_string()
}
