//! What a declaration must agree with outside its image: the `[[machine]]` and `[[fx]]` of module.toml, the rows of `[uses]` and the committed id list.

use super::ModuleDeclaration;
use crate::error::*;
use crate::module::Module;
use dkrt_sdk::declaration as layout;
use module_tables::{DeclaredId, IdChange, IdKind, id_change};

/// Where a module commits its ids, from its folder.
pub(crate) const ID_LIST: &str = "build/gen/declared_ids.txt";

/// The rows the tables of a module take on one device.
struct Rows {
    param: u32,
    page: u32,
    fx_param: u32,
    fx_send: u32,
}

impl ModuleDeclaration {
    /// Refuse a module whose declaration disagrees with its manifest or its id list, for `device`. A module with neither a table nor a list passes.
    pub(crate) fn agrees_with(&self, module: &Module, device: Option<&str>) -> Result<()> {
        self.keeps_ids(module.id_list.as_deref())?;
        if self.is_empty() {
            return Ok(());
        }
        let manifest = &module.manifest;
        let listed = |units: &[super::Unit], kind: &str, ids: Vec<&str>| {
            let declared: Vec<&str> = units.iter().map(|u| u.id.as_str()).collect();
            // a kind the tables do not hold is still declared by builder calls
            if declared.is_empty() || declared == ids {
                Ok(())
            } else {
                Err(err!(
                    "the {kind} table declares {declared:?} and module.toml lists {ids:?}: the same ids in the same order"
                ))
            }
        };
        let machines = manifest.machines.iter().map(|m| m.id.as_str()).collect();
        listed(&self.machines, "machine", machines)?;
        let effects = manifest.fxs.iter().map(|f| f.id.as_str()).collect();
        listed(&self.effects, "effect", effects)?;
        let Some(device) = device else {
            return Ok(());
        };
        let page_device = crate::devdata::by_short(device)
            .and_then(|d| d.limits.get("page_rows"))
            .is_some_and(|&rows| rows > 0);
        let rows = self.rows(page_device);
        let uses = manifest.uses.for_device(device);
        for (pool, counted, stated) in [
            ("machines.param_rows", rows.param, uses.param_rows),
            ("machines.page_rows", rows.page, uses.page_rows),
            ("fx.param_rows", rows.fx_param, uses.fx_param_rows),
            ("fx.send_rows", rows.fx_send, uses.fx_send_rows),
        ] {
            if counted != u32::from(stated) {
                return Err(err!(
                    "[uses.{device}] \"{pool}\" is {stated} and the tables take {counted}: write {counted}"
                ));
            }
        }
        Ok(())
    }

    /// A machine's knob takes a parameter row and, on a device with page rows, its knob page one page row. An effect takes a parameter row for each parameter and one for MIX, and a
    /// send row when it may run on a send bus.
    fn rows(&self, page_device: bool) -> Rows {
        let of = |units: &[super::Unit]| {
            self.parameters
                .iter()
                .filter(|(unit, _)| units.iter().any(|u| u.id == *unit))
                .count() as u32
        };
        Rows {
            param: of(&self.machines),
            page: if page_device {
                self.machines.len() as u32
            } else {
                0
            },
            fx_param: of(&self.effects) + self.effects.len() as u32,
            fx_send: self
                .effects
                .iter()
                .filter(|e| e.routes & layout::ROUTE_SEND != 0)
                .count() as u32,
        }
    }

    fn declared_ids(&self) -> Vec<DeclaredId<'_>> {
        let machines = self.machines.iter().map(|u| DeclaredId {
            kind: IdKind::Machine,
            unit: "",
            id: &u.id,
        });
        let effects = self.effects.iter().map(|u| DeclaredId {
            kind: IdKind::Effect,
            unit: "",
            id: &u.id,
        });
        let parameters = self.parameters.iter().map(|(unit, id)| DeclaredId {
            kind: IdKind::Parameter,
            unit,
            id,
        });
        machines.chain(effects).chain(parameters).collect()
    }

    fn keeps_ids(&self, list: Option<&str>) -> Result<()> {
        let declared = self.declared_ids();
        let Some(list) = list else {
            if declared.is_empty() {
                return Ok(());
            }
            let lines: Vec<String> = declared.iter().map(line).collect();
            return Err(err!(
                "the module declares tables but has no {ID_LIST}: commit it with these lines\n{}",
                lines.join("\n")
            ));
        };
        let why = match id_change(list, &declared) {
            None => return Ok(()),
            Some(IdChange::BadLine(bad)) => format!("the line {bad:?} names no id"),
            Some(IdChange::Removed(id)) => format!("`{}` is removed", line(&id)),
            Some(IdChange::Renamed(id, now)) => {
                format!("`{}` is renamed to `{}`", line(&id), line(&now))
            }
            Some(IdChange::Reordered(id)) => format!("`{}` is at another place", line(&id)),
            Some(IdChange::Unlisted(id)) => {
                return Err(err!(
                    "{ID_LIST} lacks a new id: add the line `{}`",
                    line(&id)
                ));
            }
        };
        Err(err!(
            "{ID_LIST}: {why}. A saved project names it: an id is never removed, renamed or reordered"
        ))
    }
}

/// The line of an id in the list.
fn line(id: &DeclaredId) -> String {
    match id.kind {
        IdKind::Machine => format!("machine {}", id.id),
        IdKind::Effect => format!("effect {}", id.id),
        IdKind::Parameter => format!("parameter {} {}", id.unit, id.id),
    }
}
