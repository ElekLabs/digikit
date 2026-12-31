//! What a declaration must agree with outside its image: the `[[machine]]` and `[[fx]]` of module.toml, the rows of `[uses]` and the committed id list.

use super::PackedDeclaration;
use crate::error::*;
use crate::module::Module;
use dkrt_sdk::declaration as layout;
use dkrt_sdk::places::Places;
use module_tables::{DeclaredId, IdChange, IdKind, id_change};

/// Where a module commits its ids, from its folder.
pub const ID_LIST: &str = "declared_ids.txt";

/// The rows the tables of a module take on one device.
struct Rows {
    param: u32,
    page: u32,
    fx_param: u32,
    fx_send: u32,
}

impl PackedDeclaration {
    /// Refuse a module whose declaration disagrees with its manifest or its id list, for `device`. A module with neither a table nor a list passes. With `write_ids` the caller
    /// writes the list anew from this declaration ([`PackedDeclaration::write_ids`]), so the committed one is not held against it.
    pub(crate) fn agrees_with(
        &self,
        module: &Module,
        device: Option<&str>,
        write_ids: bool,
    ) -> Result<()> {
        if !write_ids {
            self.keeps_ids(module.id(), device, module.id_list.as_deref())?;
        }
        let manifest = &module.manifest;
        let listed = |units: &[super::Unit], kind: &str, ids: Vec<&str>| {
            let declared: Vec<&str> = units.iter().map(|u| u.id.as_str()).collect();
            if declared == ids {
                Ok(())
            } else if declared.is_empty() {
                Err(err!(
                    "{}: built for an older SDK: module.toml lists the {kind}s {ids:?} and the module has no {kind} table (<dk/platform/declaration.h>)",
                    module.id()
                ))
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
        if self.is_empty() {
            return Ok(());
        }
        let Some(device) = device else {
            return Ok(());
        };
        let data = crate::devdata::by_short(device);
        if let Some(places) = data.and_then(|d| d.machine_places.as_ref()) {
            for machine in &self.machines {
                let mut free = Places::new(&places.knobs, places.level_knob, &places.words);
                for (_, parameter, keeps_level) in
                    self.parameters.iter().filter(|p| p.0 == machine.id)
                {
                    if free.take(*keeps_level).is_none() {
                        return Err(err!(
                            "the machine {:?}: the parameter {parameter:?} has no free place on {device} ({} knobs and {} words for a machine of a module)",
                            machine.id,
                            places.knobs.len(),
                            places.words.len()
                        ));
                    }
                }
            }
        }
        let page_device = data
            .and_then(|d| d.limits.get("page_rows"))
            .is_some_and(|&rows| rows > 0);
        let rows = self.rows(page_device);
        let uses = manifest.uses.for_device(device);
        // a kind that the module does not declare is not judged
        let machines = !self.machines.is_empty();
        let effects = !self.effects.is_empty();
        for (declared, pool, counted, stated) in [
            (machines, "machines.param_rows", rows.param, uses.param_rows),
            (machines, "machines.page_rows", rows.page, uses.page_rows),
            (effects, "fx.param_rows", rows.fx_param, uses.fx_param_rows),
            (effects, "fx.send_rows", rows.fx_send, uses.fx_send_rows),
        ] {
            if declared && counted != u32::from(stated) {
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
                .filter(|(unit, ..)| units.iter().any(|u| u.id == *unit))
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
            keeps_level: false,
        });
        let effects = self.effects.iter().map(|u| DeclaredId {
            kind: IdKind::Effect,
            unit: "",
            id: &u.id,
            keeps_level: false,
        });
        let parameters = self
            .parameters
            .iter()
            .map(|(unit, id, keeps_level)| DeclaredId {
                kind: IdKind::Parameter,
                unit,
                id,
                keeps_level: *keeps_level,
            });
        machines.chain(effects).chain(parameters).collect()
    }

    /// The id list of this declaration, in table order.
    fn id_list(&self) -> String {
        let mut text = String::from(
            "# The ids of this module's declaration tables. Saved projects name a value by its id: add new ids, never remove, rename or reorder one.\n",
        );
        for id in self.declared_ids() {
            text.push_str(&line(&id));
            text.push('\n');
        }
        text
    }

    /// Writes the id list of the module in `dir` anew; a declaration with no id removes it.
    pub fn write_ids(&self, dir: &std::path::Path) -> Result<()> {
        let path = dir.join(ID_LIST);
        let result = if !self.declared_ids().is_empty() {
            std::fs::write(&path, self.id_list())
        } else if path.exists() {
            std::fs::remove_file(&path)
        } else {
            Ok(())
        };
        result.map_err(|e| err!("{}: {e}", path.display()))
    }

    fn keeps_ids(&self, module: &str, device: Option<&str>, list: Option<&str>) -> Result<()> {
        let declared = self.declared_ids();
        let command = format!(
            "`mise run module:pack -- {module} --device {} --write-ids`",
            device.unwrap_or("dt2")
        );
        let Some(list) = list else {
            if declared.is_empty() {
                return Ok(());
            }
            return Err(err!(
                "the module declares tables but has no {ID_LIST} beside module.toml: write it with {command} and commit it"
            ));
        };
        let why = match id_change(list, &declared) {
            None => return Ok(()),
            Some(IdChange::BadLine(bad)) => {
                return Err(err!(
                    "{ID_LIST}: the line {bad:?} names no id: correct it (`machine <id>`, `effect <id>`, `parameter <unit> <id>`)"
                ));
            }
            Some(IdChange::Removed(id)) => format!("`{}` is removed", line(&id)),
            Some(IdChange::Renamed(id, now)) => {
                format!("`{}` is renamed to `{}`", line(&id), line(&now))
            }
            Some(IdChange::Reordered(id)) => format!("`{}` is at another place", line(&id)),
            Some(IdChange::Moved(id)) => format!("`{}` changes `keeps-level`, so its place", line(&id)),
            Some(IdChange::Unlisted(id)) => {
                return Err(err!(
                    "{ID_LIST} lacks a new id: add the line `{}` after the others of its kind, or run {command}",
                    line(&id)
                ));
            }
        };
        Err(err!(
            "{ID_LIST}: {why}. A saved project names a value by its id, so projects that hold it lose the value: put the id back. To do this on purpose, run {command} and commit the list"
        ))
    }
}

/// The line of an id in the list.
fn line(id: &DeclaredId) -> String {
    match id.kind {
        IdKind::Machine => format!("machine {}", id.id),
        IdKind::Effect => format!("effect {}", id.id),
        IdKind::Parameter => {
            let keeps = if id.keeps_level { " keeps-level" } else { "" };
            format!("parameter {} {}{keeps}", id.unit, id.id)
        }
    }
}
