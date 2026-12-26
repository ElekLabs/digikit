//! The pools of a service file: `[[service.resource]]` lowered to the `RESOURCES` and `LABELS` items of header table version 4
//! (docs/plans/extensibility.md sections 3.1 and 6.1). The owner of every pool is the service the file provides, so an item names no owner of its own; a pool
//! it draws from is named by owner and name (`core.<name>`, or a sibling of the same service).
//!
//! A pool with no `limit` has none of its own and draws from another: the item carries [`LIMIT_NONE`] as a number.

use crate::error::*;
use crate::service_decl::ServiceDecl;
use crate::service_resource::{Aggregate, Quantity, ServiceResource};
use dkheader::{
    Claim, Label, Resource, TABLE_ROWS_OWNER, aggregate, limit_kind, limit_src, name_hash,
    scale_src,
};

/// The limit value (with `limit_src` number) of a pool with no limit of its own.
pub const LIMIT_NONE: u32 = u32::MAX;

/// The items of a service's pools.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pools {
    pub resources: Vec<Resource>,
    pub labels: Vec<Label>,
    /// The `USES` items of the rows the service takes of shared platform tables (`[[service.uses]]`).
    pub claims: Vec<Claim>,
}

/// Lowers the `[[service.resource]]` and `[[service.uses]]` of the service `service` (the name its file provides). The checks of `ServiceDecl::validate` have run: a profile key exists,
/// `scale` goes with `max`, `draws_from` resolves. `device` is the one the file is packed for, whose values the `device:` limits take (none: the manifest is only checked,
/// and such a limit is 0).
pub fn lower(service: &str, decl: &ServiceDecl, device: Option<&str>) -> Result<Pools> {
    let mut pools = Pools::default();
    for r in &decl.resource {
        let who = format!("{service}: [[service.resource]] {:?}", r.name);
        let name = name_hash(&r.name);
        pools.resources.push(item(service, r, device, &who)?);
        if let Some(label) = &r.label {
            let mut text = [b' '; 4];
            text[..label.len()].copy_from_slice(label.as_bytes());
            pools.labels.push(Label { name, text });
        }
    }
    for u in &decl.uses {
        pools.claims.push(Claim {
            owner: TABLE_ROWS_OWNER,
            resource: name_hash(&u.table),
            count: u.rows,
        });
    }
    Ok(pools)
}

/// The number a `device:<key>` limit writes: the value in the device file of `device`, so that the file is right on any image.
fn device_number(device: Option<&str>, key: &str, who: &str) -> Result<u32> {
    let Some(device) = device else { return Ok(0) };
    patchkit_firmware::devdata::profile_value(device, key)
        .and_then(|v| u32::try_from(v).ok())
        .ok_or_else(|| err!("{who}: the device file of {device} has no `{key}`"))
}

/// Whether a pool of `decl` takes its number from the device the file is packed for.
pub fn needs_device(decl: &ServiceDecl) -> bool {
    decl.resource
        .iter()
        .any(|r| matches!(&r.limit, Some(Quantity::Text(t)) if t.starts_with("device:")))
}

fn item(service: &str, r: &ServiceResource, device: Option<&str>, who: &str) -> Result<Resource> {
    let (limit_src, limit) = match &r.limit {
        None => (limit_src::NUMBER, LIMIT_NONE),
        Some(Quantity::Number(n)) => (
            limit_src::NUMBER,
            u32::try_from(*n).map_err(|_| err!("{who}: limit {n} is over 32 bits"))?,
        ),
        Some(Quantity::Text(t)) if t == "init" => (limit_src::INIT, 0),
        Some(Quantity::Text(t)) if t.starts_with("device:") => (
            limit_src::NUMBER,
            device_number(device, &t["device:".len()..], who)?,
        ),
        Some(Quantity::Text(t)) => match (t.strip_prefix("profile:"), t.strip_prefix("table:")) {
            (Some(key), _) => (limit_src::PROFILE, name_hash(key)),
            (_, Some(table)) => (limit_src::TABLE, name_hash(table)),
            _ => return Err(err!("{who}: limit {t:?} is not lowered")),
        },
    };
    let (scale_src, scale) = match &r.scale {
        None => (scale_src::NONE, 0),
        Some(Quantity::Number(n)) => (
            scale_src::NUMBER,
            u32::try_from(*n).map_err(|_| err!("{who}: scale {n} is over 32 bits"))?,
        ),
        Some(Quantity::Text(t)) => match t.strip_prefix("profile:") {
            Some(key) => (scale_src::PROFILE, name_hash(key)),
            None => return Err(err!("{who}: scale {t:?} is not lowered")),
        },
    };
    let limit_kind = match (r.limit_kind, r.draws_from.as_deref()) {
        (Some(kind), _) => kind.byte(),
        (None, Some("core.dsp_cost")) => limit_kind::PHYSICAL,
        (None, _) => {
            return Err(err!(
                "{who}: `limit_kind` is required (format, physical, budget or slots): it says why the limit is what it is"
            ));
        }
    };
    let (draws_owner, draws_name) = match r.draws_from.as_deref() {
        None => (0, 0),
        Some(from) => match from.strip_prefix("core.") {
            Some(core) => (name_hash("core"), name_hash(core)),
            None => (name_hash(service), name_hash(from)),
        },
    };
    Ok(Resource {
        name: name_hash(&r.name),
        limit,
        limit_src,
        aggregate: match r.aggregate {
            Aggregate::Sum => aggregate::SUM,
            Aggregate::Max => aggregate::MAX,
        },
        scale_src,
        limit_kind,
        scale,
        draws_owner,
        draws_name,
    })
}

#[cfg(test)]
mod tests;
