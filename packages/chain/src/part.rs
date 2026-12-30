//! `Part`: a cost part of a stage, the functions the stage profile adds up, and the rule that makes the parts a partition.

/// A part of a stage: its stage id, its own id and the names of the firmware functions (anchors) that belong to it. The planner never reads it.
/// `S` is how the caller holds a function name (`&str`, `String`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Part<'a, S> {
    stage: &'a str,
    id: &'a str,
    fns: &'a [S],
}

impl<'a, S: AsRef<str>> Part<'a, S> {
    pub const fn new(stage: &'a str, id: &'a str, fns: &'a [S]) -> Part<'a, S> {
        Part { stage, id, fns }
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

/// Why a list of parts is not a partition of the functions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PartError<'a> {
    /// Two parts of one stage share an id.
    DuplicatePart { stage: &'a str, id: &'a str },
    /// A part lists no function.
    Empty { stage: &'a str, id: &'a str },
    /// A function is in two parts, or twice in one.
    SharedFn {
        name: &'a str,
        first: (&'a str, &'a str),
        second: (&'a str, &'a str),
    },
}

/// The one rule of the parts: a part id is unique in its stage, a part lists a function, and a function is in one part only.
pub fn check_parts<'a, S: AsRef<str>>(parts: &[Part<'a, S>]) -> Result<(), PartError<'a>> {
    for (i, p) in parts.iter().enumerate() {
        if parts[..i]
            .iter()
            .any(|o| o.stage == p.stage && o.id == p.id)
        {
            return Err(PartError::DuplicatePart {
                stage: p.stage,
                id: p.id,
            });
        }
        if p.fns.is_empty() {
            return Err(PartError::Empty {
                stage: p.stage,
                id: p.id,
            });
        }
        for (j, f) in p.fns.iter().enumerate() {
            let name = f.as_ref();
            let own = p.fns[..j].iter().any(|g| g.as_ref() == name);
            let other = parts[..i]
                .iter()
                .find(|o| o.fns.iter().any(|g| g.as_ref() == name));
            if own || other.is_some() {
                let first = other.map_or((p.stage, p.id), |o| (o.stage, o.id));
                return Err(PartError::SharedFn {
                    name: p.fns[j].as_ref(),
                    first,
                    second: (p.stage, p.id),
                });
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
