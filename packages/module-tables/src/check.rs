//! [`check`]: the one judgement of a whole declaration (docs/design/parameter-table.md section 2). The first problem in table order is returned. One file per table:
//! `units` (machines and effects), `parameters`, `pages`; `words` holds the rules of an id and a text.

mod pages;
mod parameters;
mod units;
mod words;

use crate::{Declaration, Memory, Problem};

/// What the module declares, judged. How many entries a table may have is the caller's, at [`crate::Table::read`].
pub fn check<M: Memory>(declaration: &Declaration<'_, M>) -> Result<(), Problem> {
    units::check(declaration)?;
    parameters::check(declaration)?;
    pages::check(declaration)
}

#[cfg(test)]
mod tests;
