use super::*;
use dkheader::{limit_src, name_hash, write_table, Resource, Table};
use dkrt_sdk::{E_CONTRACT, E_FORMAT};
use std::vec;
use std::vec::Vec;

fn bytes(t: &Table) -> Vec<u8> {
    let mut b = vec![0u8; dkheader::table_size(t)];
    write_table(t, &mut b).unwrap();
    b
}

#[test]
fn a_table_of_an_older_version_is_built_for_an_older_runtime_and_a_torn_one_is_damaged() {
    // the table version is a floor of the runtime (0.15 reads version 4 only): the file of an older packer is `E_CONTRACT`
    for old in 1..dkheader::table::VERSION {
        let mut b = bytes(&Table::default());
        b[4..6].copy_from_slice(&old.to_be_bytes());
        assert_eq!(
            KeysCopy::from_bytes(&b).err(),
            Some(E_CONTRACT),
            "version {old}"
        );
    }
    let mut newer = bytes(&Table::default());
    newer[4..6].copy_from_slice(&(dkheader::table::VERSION + 1).to_be_bytes());
    assert_eq!(KeysCopy::from_bytes(&newer).err(), Some(E_CONTRACT));
    // the magic is the table's: another word is no table
    let mut other = bytes(&Table::default());
    other[0] ^= 1;
    assert_eq!(KeysCopy::from_bytes(&other).err(), Some(E_CONTRACT));
    let b = bytes(&Table {
        needs: &[dkheader::Need {
            service: 1,
            min_version: 0,
            hard: true,
        }],
        ..Table::default()
    });
    assert_eq!(
        KeysCopy::from_bytes(&b[..b.len() - 4]).err(),
        Some(E_FORMAT)
    );
}

#[test]
fn only_a_pool_whose_limit_init_gives_is_repeated_by_init() {
    let pool = |name: &str, src: u8| Resource {
        name: name_hash(name),
        limit: 8,
        limit_src: src,
        ..Resource::default()
    };
    let b = bytes(&Table {
        resources: &[
            pool("fixed", limit_src::NUMBER),
            pool("device", limit_src::PROFILE),
            pool("table", limit_src::TABLE),
            pool("late", limit_src::INIT),
        ],
        ..Table::default()
    });
    let k = KeysCopy::from_bytes(&b).unwrap();
    // one item: the name of the init pool, whatever limit `init` gives it
    assert_eq!(k.decl.n, 1);
    let item = k.decl.items[0];
    assert_eq!(
        (item.tag, item.a, item.b),
        (Declare::RESOURCE, name_hash("late"), 0)
    );
}

#[test]
fn the_machine_and_effect_keys_are_those_of_the_groups_of_the_service_that_owns_the_kind() {
    let machines = dkheader::SERVICE_MACHINE;
    let b = bytes(&Table {
        groups: &[
            dkheader::Group {
                service: machines,
                kind: dkheader::KIND_MACHINE,
                keys: &[0x11, 0x22],
            },
            // the same local kind number of another service is not the machines'
            dkheader::Group {
                service: name_hash("other"),
                kind: dkheader::KIND_MACHINE,
                keys: &[0x99],
            },
            // and the same local number of the machines' parameters is not an effect's
            dkheader::Group {
                service: machines,
                kind: dkheader::KIND_EFFECT,
                keys: &[0x77],
            },
            dkheader::Group::of_kind(dkheader::SERVICE_EFFECT, dkheader::KIND_EFFECT, &[0x33]),
        ],
        ..Table::default()
    });
    let k = KeysCopy::from_bytes(&b).unwrap();
    assert_eq!(&k.mk[..k.nm], [0x11, 0x22]);
    assert_eq!(&k.fk[..k.nf], [0x33]);
    let mut out = [0u32; 8];
    assert_eq!(
        keys_of(
            &b,
            dkheader::SERVICE_MACHINE,
            dkheader::KIND_MACHINE,
            &mut out
        ),
        2
    );
    assert_eq!(out[..2], [0x11, 0x22]);
    assert_eq!(keys_of(&b, machines, 77, &mut out), 0);
    // the group of the machines' kind 1 is read with the machines' service and its own number only
    assert_eq!(keys_of(&b, machines, dkheader::KIND_EFFECT, &mut out), 1);
    assert_eq!(out[0], 0x77);
}

#[test]
fn the_keys_fill_the_device_rows_and_one_more_is_a_damaged_table() {
    // a module's machine keys and effect ids are bounded by the device's machine rows and effect slots, not by a count of records
    let machines: Vec<u32> = (1..=MACHINE_KEYS as u32).collect();
    let effects: Vec<u32> = (1..=FX_KEYS as u32).collect();
    let table = |m: &[u32], f: &[u32]| {
        bytes(&Table {
            groups: &[
                dkheader::Group::of_kind(dkheader::SERVICE_MACHINE, dkheader::KIND_MACHINE, m),
                dkheader::Group::of_kind(dkheader::SERVICE_EFFECT, dkheader::KIND_EFFECT, f),
            ],
            ..Table::default()
        })
    };
    let k = KeysCopy::from_bytes(&table(&machines, &effects)).unwrap();
    assert_eq!((k.nm, k.nf), (MACHINE_KEYS, FX_KEYS));
    let mut more_m = machines.clone();
    more_m.push(99);
    assert_eq!(
        KeysCopy::from_bytes(&table(&more_m, &effects)).err(),
        Some(E_FORMAT)
    );
    let mut more_f = effects.clone();
    more_f.push(99);
    assert_eq!(
        KeysCopy::from_bytes(&table(&machines, &more_f)).err(),
        Some(E_FORMAT)
    );
}
