//! How a long function name reads: `dsp.stage.fn.voice_driver` as `voice_driver`. The one rule for the list,
//! the pages and the map; the full name stays what a search finds and what a pointer shows.

use std::collections::{HashMap, HashSet};

/// The names of one database that read shorter. A name keeps its full form where the short one would be
/// another function's.
#[derive(Debug, Default)]
pub(super) struct ShortNames(HashMap<String, String>);

impl ShortNames {
    pub(super) fn of(names: &[String]) -> Self {
        let full: HashSet<&str> = names.iter().map(String::as_str).collect();
        let mut taken: HashMap<&str, HashSet<&str>> = HashMap::new();
        for name in &full {
            if let Some(short) = without_path(name) {
                taken.entry(short).or_default().insert(name);
            }
        }
        Self(
            taken
                .into_iter()
                .filter(|(short, of)| of.len() == 1 && !full.contains(short))
                .flat_map(|(short, of)| {
                    of.into_iter()
                        .map(|name| (name.to_string(), short.to_string()))
                })
                .collect(),
        )
    }

    pub(super) fn get(&self, name: &str) -> Option<&str> {
        self.0.get(name).map(String::as_str)
    }
}

/// What follows `dsp.<part>.fn.` or `cf.<part>.fn.`.
fn without_path(name: &str) -> Option<&str> {
    let rest = name
        .strip_prefix("dsp.")
        .or_else(|| name.strip_prefix("cf."))?;
    let (_, rest) = rest.split_once(".fn.")?;
    Some(rest).filter(|rest| !rest.is_empty())
}

#[cfg(test)]
mod tests;
