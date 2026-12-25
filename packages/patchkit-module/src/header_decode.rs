//! The header of a `.dkm`, `.dks` or `.dkport` and its header table as JSON: the one decoder the command line (`patchkit decode --json`), the workbench (`pk_decode_header` of
//! patchkit.wasm) and the device tools use. The format itself is `dkheader`; this file only names its parts. The file may be a prefix (the header and the
//! table behind it, as a store listing reads them): nothing past the table is looked at.

use crate::Result;
use crate::dkm::{H_NAME, H_ROLE, H_RUNTIME, H_SIZE, H_SVC_ABI, H_VERSION, ROLE_SERVICE};
use dkheader::{
    H_REG_OFF, H_REG_SIZE, HEADER, KIND_EFFECT, KIND_LFO_SHAPE, KIND_MACHINE, MAGIC, NAME_LEN,
    PackageHeader, SERVICE_EFFECT, SERVICE_LFO_SHAPE, SERVICE_MACHINE, module_type,
};
use serde_json::{Value, json};

/// The group a module is shown in: services by their role, otherwise by the type of its `IDENTITY` entry, else by the first kind of record it provides keys for.
/// `None` (unknown) when the table cannot be read.
pub(crate) fn group_of(role: u32, table: Option<&PackageHeader>) -> Option<&'static str> {
    let table = table?;
    Some(if role == ROLE_SERVICE {
        "Services"
    } else if let Some(identity) = table.identity() {
        match identity.kind() {
            module_type::MACHINE => "Machines",
            module_type::FX => "Effects",
            module_type::LFO_SHAPE => "LFO shapes",
            _ => "Tools",
        }
    } else if table
        .keys_of_service(SERVICE_MACHINE, KIND_MACHINE)
        .next()
        .is_some()
    {
        "Machines"
    } else if table
        .keys_of_service(SERVICE_EFFECT, KIND_EFFECT)
        .next()
        .is_some()
    {
        "Effects"
    } else if table
        .keys_of_service(SERVICE_LFO_SHAPE, KIND_LFO_SHAPE)
        .next()
        .is_some()
    {
        "LFO shapes"
    } else {
        "Tools"
    })
}

fn word(f: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(
        f.get(at..at.checked_add(4)?)?.try_into().ok()?,
    ))
}

fn need(n: dkheader::Need) -> Value {
    json!([n.service, n.min_version, n.hard])
}

/// The decoded header table: needs (services, then platform capabilities), claims, key groups, provided services, pools, labels and the firmware identity of a port file.
fn table_json(k: &PackageHeader) -> Value {
    json!({
        "version": k.version(),
        "needs": k.needs().map(need).collect::<Vec<_>>(),
        "platformNeeds": k.platform_needs().map(need).collect::<Vec<_>>(),
        "claims": k.claims().map(|c| json!([c.owner, c.resource, c.count])).collect::<Vec<_>>(),
        "groups": (0..k.count(dkheader::tag::KEYS))
            .filter_map(|g| k.group_ref(g))
            .map(|r| json!([r.service, r.kind, r.keys.iter().collect::<Vec<_>>()]))
            .collect::<Vec<_>>(),
        "provides": k.provides().map(|(a, b)| json!([a, b])).collect::<Vec<_>>(),
        "resources": k.resources().map(|r| json!({
            "name": r.name, "limit": r.limit, "limitSrc": r.limit_src, "aggregate": r.aggregate, "scaleSrc": r.scale_src,
            "limitKind": r.limit_kind, "scale": r.scale, "drawsOwner": r.draws_owner, "drawsName": r.draws_name,
        })).collect::<Vec<_>>(),
        "labels": k.labels().map(|l| json!([l.name, String::from_utf8_lossy(&l.text)])).collect::<Vec<_>>(),
        "fw": k.fw(0).map(|b| b.iter().map(|x| format!("{x:02x}")).collect::<String>()),
    })
}

/// `{name, role, runtime, version, size, abi, group, table, tableError}` of the bytes of a file. `table` is null (with the reason in `tableError`) when the file has no header
/// table this runtime reads: the file of an older or a newer packer, or a damaged one. Not a file of the format (a short header, another magic) is an error.
pub fn header_json(f: &[u8]) -> Result<Value> {
    if f.len() < HEADER as usize || word(f, 0) != Some(MAGIC) {
        return Err(err!("not a .dkm, .dks or port file (header)"));
    }
    let role = word(f, H_ROLE).unwrap_or(0);
    let name = &f[H_NAME..H_NAME + NAME_LEN as usize];
    let name =
        String::from_utf8_lossy(&name[..name.iter().position(|b| *b == 0).unwrap_or(name.len())])
            .into_owned();
    let table = word(f, H_REG_OFF as usize)
        .zip(word(f, H_REG_SIZE as usize))
        .and_then(|(off, size)| {
            let end = (off as usize).checked_add(size as usize)?;
            f.get(off as usize..end)
        })
        .ok_or("the header table is outside the file")
        .and_then(|t| {
            PackageHeader::parse(t).map_err(|e| match e {
                dkheader::HeaderError::Format => "no header table of this runtime",
                _ => "the header table is damaged",
            })
        });
    Ok(json!({
        "name": name,
        "role": role,
        "runtime": word(f, H_RUNTIME).unwrap_or(0),
        "version": word(f, H_VERSION).unwrap_or(0),
        "size": word(f, H_SIZE).unwrap_or(0),
        "abi": word(f, H_SVC_ABI).unwrap_or(0),
        "group": group_of(role, table.as_ref().ok()),
        "table": table.as_ref().ok().map(table_json),
        "tableError": table.as_ref().err(),
    }))
}

#[cfg(test)]
mod tests;
