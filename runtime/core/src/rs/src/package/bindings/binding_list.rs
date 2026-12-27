//! `BindingList`: which source controls which target, resolved for a reader. A pure resolver over the views the directory published: it holds nothing, so what it answers is what the
//! loaded modules declare now, in load order. The user's changes will be a second input of the same `rows`; they come with the settings interface (extensible architecture 4.9), not here.

use super::directory::Directory;
use dkrt_abi::binding::{layer, BindingRow, SourceKind, TargetId};

pub(crate) struct BindingList<'a> {
    directory: &'a Directory,
}

impl<'a> BindingList<'a> {
    pub(crate) fn over(directory: &'a Directory) -> BindingList<'a> {
        BindingList { directory }
    }

    /// Copy the bindings whose source is of `kind` into `out`, starting at the `from`th of that kind: how many were copied (fewer than `out.len()` at the end). Each row says the module
    /// that owns it and the layer that decided it. The work: each default binding up to the last one copied is read (at most one per module record times `MODULE_BINDINGS`), and only the
    /// names of the rows copied are hashed.
    pub(crate) fn rows(&self, kind: SourceKind, from: usize, out: &mut [BindingRow]) -> usize {
        let (mut skip, mut copied) = (from, 0);
        for (owner, module) in self.directory.live() {
            for i in 0..module.binding_count() {
                let Some(row) = out.get_mut(copied) else {
                    return copied;
                };
                let Some(entry) = module.binding(i) else {
                    continue;
                };
                let source = entry.source();
                if source.kind() != kind {
                    continue;
                }
                if skip > 0 {
                    skip -= 1;
                    continue;
                }
                *row = BindingRow {
                    source: source.code(),
                    target: TargetId {
                        module: module.module(),
                        item: entry.target(),
                    },
                    owner,
                    layer: layer::MODULE_DEFAULT,
                };
                copied += 1;
            }
        }
        copied
    }
}

#[cfg(test)]
mod tests;
