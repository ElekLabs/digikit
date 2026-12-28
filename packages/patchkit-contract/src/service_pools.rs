//! The pools of a service file: `[[service.resource]]` lowered to the `RESOURCES` and `LABELS` items of header table version 4
//! (docs/plans/extensibility.md sections 3.1 and 6.1). The owner of every pool is the service the file provides, so an item names no owner of its own; a pool
//! it draws from is named by owner and name (`core.<name>`, or a sibling of the same service).
//!
//! A pool with no `limit` has none of its own and draws from another: the item carries [`LIMIT_NONE`] as a number.

use crate::error::*;
use crate::resource::{Aggregate, DeviceLimits, IMAGE_TABLES, Limit, Resource as Declared, Source};
use crate::service_decl::ServiceDecl;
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
/// `scale` goes with `max`, `draws_from` resolves. `device` is the numbers of the one the file is packed for, which a packed limit takes (none: the manifest is only checked,
/// and such a limit is 0).
pub fn lower(service: &str, decl: &ServiceDecl, device: Option<&DeviceLimits>) -> Result<Pools> {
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

/// Whether a pool of `decl` takes a number from the device the file is packed for.
pub fn needs_device(decl: &ServiceDecl) -> bool {
    decl.resource.iter().any(|r| {
        [&r.limit, &r.scale]
            .into_iter()
            .flatten()
            .any(|l| matches!(l.source(IMAGE_TABLES), Ok(Source::Packed(_))))
    })
}

fn number(n: u64, what: &str, who: &str) -> Result<u32> {
    u32::try_from(n).map_err(|_| err!("{who}: {what} {n} is over 32 bits"))
}

/// Where the header says the number of `limit` is, and what it says there: (`limit_src`, value). A scale is written the same way. A packed number is 0
/// with no device (the manifest is only checked).
fn lowered(
    limit: &Limit,
    what: &str,
    device: Option<&DeviceLimits>,
    who: &str,
) -> Result<(u8, u32)> {
    Ok(
        match limit.source(IMAGE_TABLES).map_err(|e| err!("{who}: {e}"))? {
            Source::Number(n) => (limit_src::NUMBER, number(n, what, who)?),
            Source::Table(t) => (limit_src::TABLE, name_hash(t)),
            Source::Profile(key) => (limit_src::PROFILE, name_hash(key)),
            Source::Packed(name) => {
                let n = match device {
                    Some(d) => d.get(name).map_err(|e| err!("{who}: {e}"))?,
                    None => 0,
                };
                (limit_src::NUMBER, number(n, what, who)?)
            }
        },
    )
}

fn item(service: &str, r: &Declared, device: Option<&DeviceLimits>, who: &str) -> Result<Resource> {
    if let Some(d) = device {
        r.require(d, IMAGE_TABLES)
            .map_err(|e| err!("{who}: {e}"))?;
    }
    let (limit_src, limit) = match &r.limit {
        None => (limit_src::NUMBER, LIMIT_NONE),
        Some(l) => lowered(l, "limit", device, who)?,
    };
    let (scale_src, scale) = match &r.scale {
        None => (scale_src::NONE, 0),
        Some(s) => match lowered(s, "scale", device, who)? {
            (limit_src::NUMBER, n) => (scale_src::NUMBER, n),
            (limit_src::PROFILE, key) => (scale_src::PROFILE, key),
            _ => {
                return Err(err!(
                    "{who}: `scale` cannot be a platform table (the header has no such scale)"
                ));
            }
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
