//! The modules of the page: the runs of one module in the source's list (the source lists actions grouped by module, in load order). Pure functions over the module name of action `i`, so that
//! the page and its tests share one rule and no list of modules is kept: module `k` is the `k`-th run.

use core::ops::Range;

fn starts_run<'a>(module: &impl Fn(usize) -> &'a str, i: usize) -> bool {
    i == 0 || module(i) != module(i - 1)
}

/// The modules among `len` actions: the runs of one module name.
pub fn module_count<'a>(len: usize, module: impl Fn(usize) -> &'a str) -> usize {
    (0..len).filter(|&i| starts_run(&module, i)).count()
}

/// The actions of module `k`, or `None` past the last module.
pub fn module_span<'a>(
    len: usize,
    module: impl Fn(usize) -> &'a str,
    k: usize,
) -> Option<Range<usize>> {
    let start = (0..len).filter(|&i| starts_run(&module, i)).nth(k)?;
    let end = (start + 1..len)
        .find(|&i| starts_run(&module, i))
        .unwrap_or(len);
    Some(start..end)
}

/// The module that action `index` belongs to, or `None` past the last action.
pub fn module_of<'a>(len: usize, module: impl Fn(usize) -> &'a str, index: usize) -> Option<usize> {
    if index >= len {
        return None;
    }
    Some((0..index).filter(|&i| starts_run(&module, i + 1)).count())
}

#[cfg(test)]
mod tests;
