//! Writing a header table: the packer's table writer, the payload offsets it patches afterwards, and the common case of a module with machines and effects.

use crate::needs::NEED_PLATFORM;
use crate::{
    firmware::{BIND_STOCK_MAX, FW_BYTES},
    identity::IDENTITY_BYTES,
    keys::GROUP_HEAD,
    labels::label_ok,
    package_header::{u16_at, u32_at},
    records::PAYLOAD_BYTES,
    resources::resource_ok,
    shortcuts_table::{ACTION_BYTES, KEY_BINDING_BYTES},
    table::{tag, valid_tag, ENTRY_HEAD, HEAD, MAGIC, VERSION},
    table_size,
    uses::USE_BYTES,
    Claim, Group, HeaderError, PackageHeader, Table, TAIL_BYTES,
};

fn put32(out: &mut [u8], at: &mut usize, v: u32) {
    out[*at..*at + 4].copy_from_slice(&v.to_be_bytes());
    *at += 4;
}

fn put_group(out: &mut [u8], at: &mut usize, service: u32, kind: u32, keys: &[u32]) {
    put32(out, at, service);
    put32(out, at, kind);
    put32(out, at, keys.len() as u32);
    for k in keys {
        put32(out, at, *k);
    }
}

/// Writes the table (version 4, always) to `out` and returns its size. A bind item against `BIND_STOCK_MAX`,
/// a resource against the values its fields may have and a label against its characters.
pub fn write_table(t: &Table, out: &mut [u8]) -> Result<usize, HeaderError> {
    if t.bind.iter().any(|b| b.stock.len() > BIND_STOCK_MAX)
        || t.resources.iter().any(|r| !resource_ok(r))
        || t.labels.iter().any(|l| !label_ok(&l.text))
    {
        return Err(HeaderError::Count);
    }
    let version = VERSION;
    let size = table_size(t);
    if size > out.len() {
        return Err(HeaderError::Size);
    }
    out[..size].fill(0);
    let ents = t.entries();
    let n = ents.iter().filter(|e| e.1 != 0).count();
    let mut at = 0;
    put32(out, &mut at, MAGIC);
    out[at..at + 2].copy_from_slice(&version.to_be_bytes());
    out[at + 2..at + 4].copy_from_slice(&(n as u16).to_be_bytes());
    at += 4;
    for (tg, count, bytes) in ents {
        if count == 0 {
            continue;
        }
        out[at..at + 2].copy_from_slice(&tg.to_be_bytes());
        out[at + 2..at + 4].copy_from_slice(&(count as u16).to_be_bytes());
        at += 4;
        put32(out, &mut at, bytes as u32);
        if !valid_tag(tg, count) {
            return Err(HeaderError::Tag);
        }
        if tg == tag::NEEDS {
            for (list, platform) in [(t.needs, 0), (t.platform_needs, NEED_PLATFORM)] {
                for x in list {
                    put32(out, &mut at, x.service);
                    put32(out, &mut at, x.min_version);
                    put32(out, &mut at, u32::from(x.hard) | platform);
                }
            }
        } else if tg == tag::USES {
            for x in t.claims {
                put32(out, &mut at, x.owner);
                put32(out, &mut at, x.resource);
                put32(out, &mut at, x.count);
            }
        } else if tg == tag::KEYS {
            for g in t.groups {
                put_group(out, &mut at, g.service, g.kind, g.keys);
            }
        } else if tg == tag::RESOURCES {
            for x in t.resources {
                put32(out, &mut at, x.name);
                put32(out, &mut at, x.limit);
                out[at..at + 4].copy_from_slice(&[
                    x.limit_src,
                    x.aggregate,
                    x.scale_src,
                    x.limit_kind,
                ]);
                at += 4;
                put32(out, &mut at, x.scale);
                put32(out, &mut at, x.draws_owner);
                put32(out, &mut at, x.draws_name);
            }
        } else if tg == tag::LABELS {
            for x in t.labels {
                put32(out, &mut at, x.name);
                out[at..at + 4].copy_from_slice(&x.text);
                at += 4;
            }
        } else if tg == tag::ACTIONS {
            for x in t.actions {
                x.write(&mut out[at..at + ACTION_BYTES]);
                at += ACTION_BYTES;
            }
        } else if tg == tag::KEY_BINDINGS {
            for x in t.key_bindings {
                x.write(&mut out[at..at + KEY_BINDING_BYTES]);
                at += KEY_BINDING_BYTES;
            }
        } else if tg == tag::IDENTITY {
            if let Some(x) = &t.identity {
                x.write(&mut out[at..at + IDENTITY_BYTES]);
                at += IDENTITY_BYTES;
            }
        } else if tg == tag::KINDS {
            for x in t.kinds {
                put32(out, &mut at, x.kind);
                put32(out, &mut at, x.len);
                put32(out, &mut at, x.entry);
            }
        } else if tg == tag::SLOTS {
            for x in t.slots {
                put32(out, &mut at, x.id);
                put32(out, &mut at, x.flags);
                if version >= 2 {
                    put32(out, &mut at, x.entry);
                }
            }
        } else if tg == tag::BIND {
            for x in t.bind {
                put32(out, &mut at, x.site);
                put32(out, &mut at, x.addr);
                put32(out, &mut at, x.stock.len() as u32);
                put32(out, &mut at, x.tramp);
                out[at..at + x.stock.len()].copy_from_slice(x.stock);
                at += x.stock.len().div_ceil(4) * 4;
            }
        } else if tg == tag::FW {
            for x in t.fw {
                out[at..at + FW_BYTES].copy_from_slice(x);
                at += FW_BYTES;
            }
        } else if tg == tag::FWNAMES {
            for x in t.names {
                put32(out, &mut at, x.hash);
                put32(out, &mut at, x.addr);
                out[at..at + 2].copy_from_slice(&x.n.to_be_bytes());
                out[at + 2] = x.kind;
                out[at + 3] = x.flags;
                at += 4;
            }
        } else if tg == tag::SITES {
            for x in t.sites {
                put32(out, &mut at, x.hash);
                put32(out, &mut at, x.addr);
                out[at..at + 2].copy_from_slice(&x.len.to_be_bytes());
                out[at + 2] = x.kind;
                out[at + 3] = x.flags;
                out[at + 4..at + 12].copy_from_slice(&x.check);
                at += 12;
            }
        } else if tg == tag::TAILS {
            for x in t.tails {
                put32(out, &mut at, x.hash);
                x.recipe.write(&mut out[at..at + TAIL_BYTES - 4]);
                at += TAIL_BYTES - 4;
            }
        } else if tg == tag::PAYLOADS {
            for x in t.payloads {
                put32(out, &mut at, x.service);
                out[at..at + 2].copy_from_slice(&x.kind.to_be_bytes());
                // the reserved half word stays 0
                at += 4;
                put32(out, &mut at, x.offset);
                put32(out, &mut at, x.bytes);
            }
        } else {
            let list = if tg == tag::HOOKS {
                t.hooks
            } else if tg == tag::EXPORTS {
                t.exports
            } else if tg == tag::PROVIDES {
                t.provides
            } else if tg == tag::CALLBACK_ORDER {
                t.callback_order.as_slice()
            } else {
                t.service_imports
            };
            for x in list {
                put32(out, &mut at, x.a);
                put32(out, &mut at, x.b);
            }
        }
    }
    debug_assert_eq!(at, size);
    Ok(size)
}

/// Sets the offsets of the `PAYLOADS` items of the table `bytes` that `write_table` wrote (the packer knows them only after the file's layout, which the table's size
/// decides; an item's size does not depend on its offset). `offsets[i]` is the offset of item `i`. `Size` when the table has other items than `offsets`.
pub fn set_payload_offsets(bytes: &mut [u8], offsets: &[u32]) -> Result<(), HeaderError> {
    PackageHeader::parse(bytes)?;
    let n = u16_at(bytes, 6) as usize;
    let mut at = HEAD;
    for _ in 0..n {
        let tg = u16_at(bytes, at);
        let count = u16_at(bytes, at + 2) as usize;
        let len = u32_at(bytes, at + 4) as usize;
        if tg == tag::PAYLOADS {
            if count != offsets.len() {
                return Err(HeaderError::Size);
            }
            for (i, off) in offsets.iter().enumerate() {
                let item = at + ENTRY_HEAD + PAYLOAD_BYTES * i + 8;
                bytes[item..item + 4].copy_from_slice(&off.to_be_bytes());
            }
            return Ok(());
        }
        at += ENTRY_HEAD + len;
    }
    if offsets.is_empty() {
        Ok(())
    } else {
        Err(HeaderError::Size)
    }
}

/// Writes the table of a module that declares machines and effects (and nothing else of R12): the uses of the three row kinds and the record
/// bytes (a zero count is left out), and the machine and effect keys. The packer's common case.
pub fn write_keys(
    rows: (u32, u32, u32),
    record_bytes: u32,
    machine_keys: &[u32],
    fx_keys: &[u32],
    out: &mut [u8],
) -> Result<usize, HeaderError> {
    let mut claims = [Claim {
        owner: 0,
        resource: 0,
        count: 0,
    }; 4];
    let mut n = 0;
    for (pool, count) in [
        (crate::POOL_MACHINE_ROWS, rows.0),
        (crate::POOL_PARAM_ROWS, rows.1),
        (crate::POOL_PAGE_ROWS, rows.2),
        (crate::POOL_RECORD_BYTES, record_bytes),
    ] {
        if count != 0 {
            claims[n] = Claim {
                owner: pool.0,
                resource: pool.1,
                count,
            };
            n += 1;
        }
    }
    let mut groups = [Group {
        service: 0,
        kind: 0,
        keys: &[],
    }; 2];
    let mut g = 0;
    if !machine_keys.is_empty() {
        groups[g] = Group {
            service: crate::SERVICE_MACHINE,
            kind: crate::KIND_MACHINE,
            keys: machine_keys,
        };
        g += 1;
    }
    if !fx_keys.is_empty() {
        groups[g] = Group {
            service: crate::SERVICE_EFFECT,
            kind: crate::KIND_EFFECT,
            keys: fx_keys,
        };
        g += 1;
    }
    write_table(
        &Table {
            claims: &claims[..n],
            groups: &groups[..g],
            ..Table::default()
        },
        out,
    )
}

/// Size of the table `write_keys` writes.
pub fn keys_size(
    rows: (u32, u32, u32),
    record_bytes: u32,
    n_machines: usize,
    n_fx: usize,
) -> usize {
    let uses = [rows.0, rows.1, rows.2, record_bytes]
        .iter()
        .filter(|c| **c != 0)
        .count();
    let mut size = HEAD;
    if uses != 0 {
        size += ENTRY_HEAD + USE_BYTES * uses;
    }
    if n_machines + n_fx != 0 {
        size += ENTRY_HEAD; // one KEYS entry, one group for each kind that has keys
    }
    if n_machines != 0 {
        size += GROUP_HEAD + 4 * n_machines;
    }
    if n_fx != 0 {
        size += GROUP_HEAD + 4 * n_fx;
    }
    size
}

#[cfg(test)]
mod tests;
