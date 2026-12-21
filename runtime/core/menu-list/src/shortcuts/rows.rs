//! The page's rows: one header row for each run of actions of one module, then the module's actions. Pure functions over the module name of action `i`, so that the page and its tests
//! share one rule and no list of rows is kept.

/// One row of the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row<'a> {
    /// The header of a module.
    Header(&'a str),
    /// Action `index` of the source.
    Action(usize),
}

fn starts_run<'a>(module: &impl Fn(usize) -> &'a str, i: usize) -> bool {
    i == 0 || module(i) != module(i - 1)
}

/// The rows of `len` actions: the actions and a header for each run of one module.
pub fn row_count<'a>(len: usize, module: impl Fn(usize) -> &'a str) -> usize {
    len + (0..len).filter(|&i| starts_run(&module, i)).count()
}

/// The row at `row`, or `None` past the last.
pub fn row_at<'a>(len: usize, module: impl Fn(usize) -> &'a str, row: usize) -> Option<Row<'a>> {
    let mut at = 0;
    for i in 0..len {
        if starts_run(&module, i) {
            if at == row {
                return Some(Row::Header(module(i)));
            }
            at += 1;
        }
        if at == row {
            return Some(Row::Action(i));
        }
        at += 1;
    }
    None
}

/// The row that shows action `index`, or `None` past the last action.
pub fn row_of<'a>(len: usize, module: impl Fn(usize) -> &'a str, index: usize) -> Option<usize> {
    if index >= len {
        return None;
    }
    let headers = (0..=index).filter(|&i| starts_run(&module, i)).count();
    Some(index + headers)
}

#[cfg(test)]
mod tests;
