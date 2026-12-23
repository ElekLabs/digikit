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
    /// that owns it and the layer that decided it.
    pub(crate) fn rows(&self, kind: SourceKind, from: usize, out: &mut [BindingRow]) -> usize {
        let (mut seen, mut copied) = (0usize, 0usize);
        self.directory.each(|owner, module| {
            for b in module.defaults() {
                if b.source.kind() != kind {
                    continue;
                }
                if seen >= from {
                    if let Some(slot) = out.get_mut(copied) {
                        *slot = BindingRow {
                            source: b.source.code(),
                            target: TargetId {
                                module: module.module(),
                                item: b.target,
                            },
                            owner,
                            layer: layer::MODULE_DEFAULT,
                        };
                        copied += 1;
                    }
                }
                seen += 1;
            }
        });
        copied
    }
}

#[cfg(test)]
mod tests;
