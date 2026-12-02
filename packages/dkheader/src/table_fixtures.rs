//! Builders the unit tests of the header table share: a written table, a raw table, and the item values they use.

extern crate std;
use crate::table::MAGIC;
#[allow(unused_imports)]
use crate::*;
use std::{vec, vec::Vec};

/// The bytes of the table `t` writes, checked against `table_size`.
pub(crate) fn written(t: &Table) -> Vec<u8> {
    let mut out = vec![0xaau8; table_size(t)];
    let n = write_table(t, &mut out).unwrap();
    assert_eq!((n, n % 4), (out.len(), 0));
    out
}

pub(crate) fn resource(name: &str) -> Resource {
    Resource {
        name: name_hash(name),
        limit: 8,
        limit_src: limit_src::NUMBER,
        aggregate: aggregate::SUM,
        scale_src: scale_src::NONE,
        limit_kind: limit_kind::BUDGET,
        scale: 0,
        draws_owner: 0,
        draws_name: 0,
    }
}

pub(crate) fn table_with(groups: &[(u32, u32, &[u32])]) -> Vec<u8> {
    let kg: Vec<Group> = groups
        .iter()
        .map(|g| Group {
            service: g.0,
            kind: g.1,
            keys: g.2,
        })
        .collect();
    let t = Table {
        groups: &kg,
        ..Table::default()
    };
    let mut out = vec![0u8; table_size(&t)];
    write_table(&t, &mut out).unwrap();
    out
}

pub(crate) fn table_of_groups(groups: &[Group]) -> Vec<u8> {
    written(&Table {
        groups,
        ..Table::default()
    })
}

/// A table with the entries `(tag, count, payload)` and the version `v`.
pub(crate) fn raw(v: u16, ents: &[(u16, u16, &[u8])]) -> Vec<u8> {
    let mut b = Vec::new();
    b.extend_from_slice(&MAGIC.to_be_bytes());
    b.extend_from_slice(&v.to_be_bytes());
    b.extend_from_slice(&(ents.len() as u16).to_be_bytes());
    for (tg, count, body) in ents {
        b.extend_from_slice(&tg.to_be_bytes());
        b.extend_from_slice(&count.to_be_bytes());
        b.extend_from_slice(&(body.len() as u32).to_be_bytes());
        b.extend_from_slice(body);
    }
    b
}
