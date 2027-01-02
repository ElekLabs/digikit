//! `CostGroup`: the functions of a stage whose cost the stage profile adds up, and the rule that makes the groups a partition.

/// A cost group of a stage: its stage id, its own id and the names of the firmware functions (anchors) that belong to it. The planner
/// never reads it. `S` is how the caller holds a function name (`&str`, `String`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CostGroup<'a, S> {
    stage: &'a str,
    id: &'a str,
    fns: &'a [S],
}

impl<'a, S: AsRef<str>> CostGroup<'a, S> {
    pub const fn new(stage: &'a str, id: &'a str, fns: &'a [S]) -> CostGroup<'a, S> {
        CostGroup { stage, id, fns }
    }

    pub const fn stage(&self) -> &'a str {
        self.stage
    }

    pub const fn id(&self) -> &'a str {
        self.id
    }

    pub const fn fns(&self) -> &'a [S] {
        self.fns
    }
}

/// What the cost of a group belongs to. Several nodes share one sum: it is shown for all of them together, never divided.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CostShare<'a, S> {
    /// The nodes of the signal path that the functions run for.
    Nodes(&'a [S]),
    /// No step of the sound, with the reason.
    Outside(&'a str),
}

/// Why a list of cost groups is not a partition of the functions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CostGroupError<'a> {
    /// Two groups of one stage share an id.
    DuplicateGroup { stage: &'a str, id: &'a str },
    /// A group lists no function.
    Empty { stage: &'a str, id: &'a str },
    /// A function is in two groups, or twice in one.
    SharedFn {
        name: &'a str,
        first: (&'a str, &'a str),
        second: (&'a str, &'a str),
    },
}

/// The one rule of the cost groups: a group id is unique in its stage, a group lists a function, and a function is in one group only.
pub fn check_cost_groups<'a, S: AsRef<str>>(
    groups: &[CostGroup<'a, S>],
) -> Result<(), CostGroupError<'a>> {
    for (i, g) in groups.iter().enumerate() {
        if groups[..i]
            .iter()
            .any(|o| o.stage == g.stage && o.id == g.id)
        {
            return Err(CostGroupError::DuplicateGroup {
                stage: g.stage,
                id: g.id,
            });
        }
        if g.fns.is_empty() {
            return Err(CostGroupError::Empty {
                stage: g.stage,
                id: g.id,
            });
        }
        for (j, f) in g.fns.iter().enumerate() {
            let name = f.as_ref();
            let own = g.fns[..j].iter().any(|o| o.as_ref() == name);
            let other = groups[..i]
                .iter()
                .find(|o| o.fns.iter().any(|f| f.as_ref() == name));
            if own || other.is_some() {
                let first = other.map_or((g.stage, g.id), |o| (o.stage, o.id));
                return Err(CostGroupError::SharedFn {
                    name: g.fns[j].as_ref(),
                    first,
                    second: (g.stage, g.id),
                });
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
