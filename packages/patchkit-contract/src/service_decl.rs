//! `[service]` of a manifest: what a service declares of its own capacity and records (docs/plans/runtime-contract-and-lifecycle.md, section 5).
//! The checks run where a manifest is validated (`module check`, `service-check`, `patchkit gen`); `service_pools` packs the resources.

use crate::error::*;
use crate::service_record::ServiceRecord;
use crate::service_resource::{Aggregate, CORE_RESOURCES, Quantity, ServiceResource};
use crate::service_use::ServiceUse;
use serde::Deserialize;
use std::collections::BTreeSet;

/// The `[service]` table: `[[service.resource]]`, `[[service.record]]` and `[[service.uses]]`.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ServiceDecl {
    /// A test-only service (a fixture): its `[[service]]` row is marked `test = true`, so the public SDK headers, docs and templates leave it out.
    #[serde(default)]
    pub test: bool,
    #[serde(default)]
    pub resource: Vec<ServiceResource>,
    #[serde(default)]
    pub record: Vec<ServiceRecord>,
    #[serde(default)]
    pub uses: Vec<ServiceUse>,
    /// Said by a service that declares no pool, with [`Self::pools_reason`]: none of its limits is shared by all modules and known from a module's file.
    #[serde(default)]
    pub pools: Option<NoPools>,
    #[serde(default)]
    pub pools_reason: Option<String>,
}

/// The one word `[service] pools` takes.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum NoPools {
    None,
}

impl ServiceDecl {
    pub fn is_empty(&self) -> bool {
        self.resource.is_empty()
            && self.record.is_empty()
            && self.uses.is_empty()
            && self.pools.is_none()
    }

    /// Checks one service's declarations: unique names and kinds, `profile:` keys that every runtime device file has, `draws_from` that resolves,
    /// `scale` only with `max`. `has_key` says whether a profile key exists.
    pub fn validate(&self, id: &str, has_key: &dyn Fn(&str) -> bool) -> Result<()> {
        if self.pools.is_some() && !self.resource.is_empty() {
            return Err(err!(
                "{id}: [service] pools = \"none\" and a [[service.resource]]: say one of the two"
            ));
        }
        let reason = self
            .pools_reason
            .as_deref()
            .is_some_and(|r| !r.trim().is_empty());
        if self.pools.is_some() != reason {
            return Err(err!(
                "{id}: [service] pools = \"none\" and pools_reason go together"
            ));
        }
        let mut names = BTreeSet::new();
        for r in &self.resource {
            let who = format!("{id}: [[service.resource]] {:?}", r.name);
            if !valid_name(&r.name) {
                return Err(err!(
                    "{who}: use lowercase ascii letters, digits and `_`, starting with a letter"
                ));
            }
            if !names.insert(r.name.as_str()) {
                return Err(err!("{who} is declared twice"));
            }
            match &r.limit {
                None | Some(Quantity::Number(_)) => {}
                Some(Quantity::Text(t)) if t == "init" => {}
                Some(Quantity::Text(t)) if t.starts_with("table:") => {
                    // the names of the platform tables are checked when the tables are declared (a later step)
                    if !valid_name(&t["table:".len()..]) {
                        return Err(err!(
                            "{who}: limit {t:?}: a table name is lowercase ascii letters, digits and `_`, starting with a letter"
                        ));
                    }
                }
                Some(Quantity::Text(t)) => match t.strip_prefix("device:") {
                    Some(key) if has_key(key) => {}
                    _ => profile_key(&who, "limit", t, has_key)?,
                },
            }
            if let Some(unit) = &r.unit
                && (!(1..=16).contains(&unit.len())
                    || !unit.bytes().all(|c| (0x20..=0x7e).contains(&c)))
            {
                return Err(err!(
                    "{who}: unit {unit:?} is 1 to 16 printable ascii characters"
                ));
            }
            if let Some(label) = &r.label
                && !label_ok(label)
            {
                return Err(err!(
                    "{who}: label {label:?} is 1 to 4 printable ascii characters"
                ));
            }
            match (&r.scale, r.aggregate) {
                (None, _) => {}
                (Some(_), Aggregate::Sum) => {
                    return Err(err!("{who}: `scale` belongs to `aggregate = \"max\"`"));
                }
                (Some(Quantity::Number(_)), Aggregate::Max) => {}
                (Some(Quantity::Text(t)), Aggregate::Max) => {
                    profile_key(&who, "scale", t, has_key)?
                }
            }
        }
        for r in &self.resource {
            let Some(from) = &r.draws_from else { continue };
            let who = format!("{id}: [[service.resource]] {:?}", r.name);
            let ok = match from.strip_prefix("core.") {
                Some(core) => CORE_RESOURCES.contains(&core),
                None => from != &r.name && names.contains(from.as_str()),
            };
            if !ok {
                return Err(err!(
                    "{who}: draws_from {from:?} is neither `core.<name>` ({}) nor another resource of this service",
                    CORE_RESOURCES.join(", ")
                ));
            }
        }
        let (mut record_names, mut kinds) = (BTreeSet::new(), BTreeSet::new());
        for r in &self.record {
            let who = format!("{id}: [[service.record]] {:?}", r.name);
            if !valid_name(&r.name) {
                return Err(err!(
                    "{who}: use lowercase ascii letters, digits and `_`, starting with a letter"
                ));
            }
            if !record_names.insert(r.name.as_str()) {
                return Err(err!("{who} is declared twice"));
            }
            if !kinds.insert(r.kind) {
                return Err(err!("{who}: kind {} is used twice", r.kind));
            }
            if r.kind == 0 || r.len < 8 || r.len % 4 != 0 {
                return Err(err!(
                    "{who}: the kind is 0, or the length is not a multiple of 4 from 8"
                ));
            }
            for pool in r.claims.keys() {
                if !names.contains(pool.as_str()) {
                    return Err(err!(
                        "{who}: claims {pool:?}, which is no [[service.resource]] of this service"
                    ));
                }
            }
        }
        let mut tables = BTreeSet::new();
        for u in &self.uses {
            let who = format!("{id}: [[service.uses]] {:?}", u.table);
            if !valid_name(&u.table) {
                return Err(err!(
                    "{who}: a table name is lowercase ascii letters, digits and `_`, starting with a letter"
                ));
            }
            if !tables.insert(u.table.as_str()) {
                return Err(err!("{who} is declared twice"));
            }
            if u.rows == 0 {
                return Err(err!("{who}: `rows` is at least 1"));
            }
            if self.resource.iter().any(|r| {
                matches!(&r.limit, Some(Quantity::Text(t)) if t.strip_prefix("table:") == Some(u.table.as_str()))
            }) {
                return Err(err!(
                    "{who}: the service also holds this table through a `table:` limit; a table is held whole or shared by rows, not both"
                ));
            }
        }
        Ok(())
    }
}

/// A `label` of 1 to 4 printable ASCII characters (space to tilde).
fn label_ok(s: &str) -> bool {
    (1..=4).contains(&s.len()) && s.bytes().all(|c| (0x20..=0x7e).contains(&c))
}

fn valid_name(s: &str) -> bool {
    s.bytes().next().is_some_and(|c| c.is_ascii_lowercase())
        && s.bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_')
}

/// `text` of `field` must be `profile:<key>` with a key of the device files.
fn profile_key(who: &str, field: &str, text: &str, has_key: &dyn Fn(&str) -> bool) -> Result<()> {
    match text.strip_prefix("profile:") {
        Some(key) if has_key(key) => Ok(()),
        Some(key) => Err(err!(
            "{who}: {field} {text:?}: no integer `{key}` in [limits] or [digikit] of every runtime device file (devices/*.toml)"
        )),
        None => Err(err!(
            "{who}: {field} {text:?} is not a number, \"profile:<key>\"{}",
            if field == "limit" {
                ", \"device:<key>\", \"table:<name>\" or \"init\""
            } else {
                ""
            }
        )),
    }
}

#[cfg(test)]
mod tests;
