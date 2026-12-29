//! Which functions belong together. The same functions and calls give the same blocks, in three steps:
//! the classes of the symbols, with the helpers that only a class calls or that call only it; then, among
//! the rest, the strongest call ties first; then what calls say nothing about, by address.

mod blocks;

use std::collections::{BTreeMap, BTreeSet};

use super::{Block, class_name::class_of};
use blocks::Blocks;

#[cfg(test)]
mod tests;

/// A class with fewer functions makes no block of its own.
const CLASS_MIN: usize = 6;
/// Calls join functions up to this many in a block.
const BLOCK_MAX: usize = 80;
/// A smaller group by calls goes to the functions of its address neighbourhood.
const BLOCK_MIN: usize = 4;
/// The most functions of a block by address.
const NEAR_MAX: usize = 60;
/// A gap between two addresses that ends a neighbourhood, in the processor's unit.
const NEAR_GAP: i64 = 0x10000;

/// What grouping knows of a function. The members come in the order of their addresses.
pub(super) struct Member<'a> {
    pub(super) entry: i64,
    pub(super) name: Option<&'a str>,
    pub(super) short_name: Option<&'a str>,
    pub(super) name_source: Option<&'a str>,
}

/// The blocks of `members`, the largest first. `calls` are pairs of indexes, each once.
pub(super) fn group(members: &[Member<'_>], calls: &[(usize, usize)]) -> Vec<Block> {
    let mut blocks = Blocks::new(members.len());
    let classes = by_class(members, &mut blocks);
    take_helpers(calls, &classes, &mut blocks);
    join_by_calls(members.len(), calls, &classes, &mut blocks);
    named(members, calls, &classes, blocks)
}

/// The class of each member that is in a class block.
fn by_class<'a>(members: &[Member<'a>], blocks: &mut Blocks) -> Vec<Option<&'a str>> {
    let mut classes: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (at, member) in members.iter().enumerate() {
        if let Some(class) = member.name.and_then(class_of) {
            classes.entry(class).or_default().push(at);
        }
    }
    let mut of = vec![None; members.len()];
    for (class, found) in classes {
        if found.len() < CLASS_MIN {
            continue;
        }
        for &at in &found {
            of[at] = Some(class);
            blocks.join(found[0], at);
        }
    }
    of
}

/// A function without a class whose every caller and callee is of one class block goes with it.
fn take_helpers(calls: &[(usize, usize)], classes: &[Option<&str>], blocks: &mut Blocks) {
    // None: no tie seen. Some(None): ties to more than one place.
    let mut only: Vec<Option<Option<usize>>> = vec![None; classes.len()];
    for &(a, b) in calls {
        for (helper, other) in [(a, b), (b, a)] {
            if classes[helper].is_some() {
                continue;
            }
            let block = classes[other].map(|_| blocks.of(other));
            only[helper] = match only[helper] {
                None => Some(block),
                Some(seen) if seen == block => Some(seen),
                Some(_) => Some(None),
            };
        }
    }
    for (helper, block) in only.into_iter().enumerate() {
        if let Some(Some(block)) = block {
            blocks.join(block, helper);
        }
    }
}

fn join_by_calls(
    count: usize,
    calls: &[(usize, usize)],
    classes: &[Option<&str>],
    blocks: &mut Blocks,
) {
    let mut callers = vec![0u32; count];
    for &(_, to) in calls {
        callers[to] += 1;
    }
    // a helper that everybody calls ties little together
    let mut ties: BTreeMap<(usize, usize), f64> = BTreeMap::new();
    for &(from, to) in calls {
        *ties.entry((from.min(to), from.max(to))).or_default() +=
            (1.0 + f64::from(callers[to])).powf(-0.7);
    }
    let mut ties: Vec<_> = ties.into_iter().collect();
    // stable: ties of one strength stay in the order of their members
    ties.sort_by(|a, b| b.1.total_cmp(&a.1));
    let of_a_class: BTreeSet<usize> = (0..count)
        .filter(|&at| classes[at].is_some())
        .map(|at| blocks.of(at))
        .collect();
    let classed: Vec<bool> = (0..count)
        .map(|at| of_a_class.contains(&blocks.of(at)))
        .collect();
    for ((a, b), _) in ties {
        if !classed[a] && !classed[b] && blocks.size(a) + blocks.size(b) <= BLOCK_MAX {
            blocks.join(a, b);
        }
    }
}

fn named(
    members: &[Member<'_>],
    calls: &[(usize, usize)],
    classes: &[Option<&str>],
    mut blocks: Blocks,
) -> Vec<Block> {
    let mut grouped: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for at in 0..members.len() {
        grouped.entry(blocks.of(at)).or_default().push(at);
    }
    // the calls that stay inside a block, per member
    let mut inside = vec![0u32; members.len()];
    for &(a, b) in calls {
        if blocks.of(a) == blocks.of(b) {
            inside[a] += 1;
            inside[b] += 1;
        }
    }
    let mut found = Vec::new();
    let mut alone = Vec::new();
    for functions in grouped.into_values() {
        if let Some(class) = functions.iter().find_map(|&at| classes[at]) {
            found.push(Block {
                name: class.to_string(),
                functions,
            });
        } else if functions.len() < BLOCK_MIN {
            alone.extend(functions);
        } else {
            found.push(Block {
                name: around(members, &inside, &functions),
                functions,
            });
        }
    }
    alone.sort_unstable();
    found.extend(neighbourhoods(members, &alone));
    found.sort_by(|a, b| {
        (b.functions.len(), a.functions[0]).cmp(&(a.functions.len(), b.functions[0]))
    });
    tell_apart(members, &mut found);
    found
}

/// The member with a name that is a fact and the most calls inside the block, and how many more there are.
/// Without one, where the block lies.
fn around(members: &[Member<'_>], inside: &[u32], functions: &[usize]) -> String {
    let anchor = functions
        .iter()
        .copied()
        .filter(|&at| is_fact(&members[at]))
        .max_by_key(|&at| (inside[at], std::cmp::Reverse(at)));
    let Some(anchor) = anchor else {
        return range(members, functions);
    };
    let member = &members[anchor];
    let name = member.short_name.or(member.name).unwrap_or_default();
    match functions.len() - 1 {
        0 => name.to_string(),
        more => format!("{name} +{more}"),
    }
}

/// A name that says what the function is: not one that describes what a run saw, and not one that a
/// disassembler made up of an address.
fn is_fact(member: &Member<'_>) -> bool {
    matches!(
        member.name_source,
        Some("symbol" | "declared" | "finding" | "carried")
    ) && member.name.is_some_and(|name| {
        !["thunk_", "switchD_", "FUN_"]
            .iter()
            .any(|made_up| name.starts_with(made_up))
    })
}

/// The entries of the first and the last function, in the order of their addresses.
fn range(members: &[Member<'_>], functions: &[usize]) -> String {
    let first = members[functions[0]].entry;
    match members[functions[functions.len() - 1]].entry {
        last if last == first => format!("{first:x}"),
        last => format!("{first:x}–{last:x}"),
    }
}

fn neighbourhoods(members: &[Member<'_>], alone: &[usize]) -> Vec<Block> {
    let mut runs: Vec<Vec<usize>> = Vec::new();
    for &at in alone {
        match runs.last_mut() {
            Some(run)
                if run.len() < NEAR_MAX
                    && members[at].entry - members[run[run.len() - 1]].entry <= NEAR_GAP =>
            {
                run.push(at)
            }
            _ => runs.push(vec![at]),
        }
    }
    runs.into_iter()
        .map(|functions| Block {
            name: range(members, &functions),
            functions,
        })
        .collect()
}

/// Blocks of one name get the address of their first function.
fn tell_apart(members: &[Member<'_>], blocks: &mut [Block]) {
    let mut seen: BTreeMap<String, u32> = BTreeMap::new();
    for block in blocks.iter() {
        *seen.entry(block.name.clone()).or_default() += 1;
    }
    for block in blocks {
        if seen[&block.name] > 1 {
            let first = members[block.functions[0]].entry;
            block.name = format!("{} · {first:x}", block.name);
        }
    }
}
