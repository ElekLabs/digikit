use super::*;
use dkheader::{write_table, KindDecl, Pair, Slot, Table};
use std::vec;
use std::vec::Vec;

const KEEP: Table<'static> = Table {
    needs: &[],
    platform_needs: &[],
    claims: &[],
    groups: &[],
    kinds: &[],
    slots: &[],
    hooks: &[],
    exports: &[],
    resources: &[],
    provides: &[],
    bind: &[],
    fw: &[],
    names: &[],
    sites: &[],
    tails: &[],
    callback_order: None,
    service_imports: &[],
    payloads: &[],
    labels: &[],
    actions: &[],
    key_bindings: &[],
    identity: None,
};

fn bytes(t: &Table) -> Vec<u8> {
    let mut b = vec![0u8; dkheader::table_size(t)];
    write_table(t, &mut b).unwrap();
    b
}

fn check(role: u32, t: &Table) -> Result<(), i32> {
    let b = bytes(t);
    role_ok(role, &PackageHeader::parse(&b).unwrap())
}

const ONE: &[Pair] = &[Pair { a: 7, b: 0x010000 }];

#[test]
fn the_role_word_is_read_big_endian_from_the_header() {
    let mut head = [0u8; 64];
    assert_eq!(role_of(&head), 0);
    head[dkheader::H_ROLE as usize + 3] = 1;
    assert_eq!(role_of(&head), 1);
    head[dkheader::H_ROLE as usize] = 1;
    assert_eq!(role_of(&head), 0x0100_0001);
}

#[test]
fn a_module_with_nothing_for_a_service_is_ok() {
    assert_eq!(check(0, &KEEP), Ok(()));
}

#[test]
fn a_module_with_a_provides_hooks_kinds_slots_or_fw_item_is_refused() {
    assert_eq!(
        check(
            0,
            &Table {
                provides: ONE,
                ..KEEP
            }
        ),
        Err(E_FORMAT)
    );
    assert_eq!(
        check(
            0,
            &Table {
                hooks: &[Pair { a: 9, b: 4 }],
                ..KEEP
            }
        ),
        Err(E_FORMAT)
    );
    assert_eq!(
        check(
            0,
            &Table {
                kinds: &[KindDecl {
                    kind: 90,
                    len: 16,
                    entry: 8
                }],
                ..KEEP
            }
        ),
        Err(E_FORMAT)
    );
    assert_eq!(
        check(
            0,
            &Table {
                slots: &[Slot {
                    id: 7,
                    flags: 0,
                    entry: 0
                }],
                ..KEEP
            }
        ),
        Err(E_FORMAT)
    );
    assert_eq!(
        check(
            0,
            &Table {
                fw: &[[0; 8]],
                ..KEEP
            }
        ),
        Err(E_FORMAT)
    );
}

#[test]
fn callback_order_must_belong_to_the_providing_service() {
    let order = Table {
        provides: ONE,
        callback_order: Some(Pair {
            a: ONE[0].a,
            b: 100,
        }),
        ..KEEP
    };
    assert_eq!(check(1, &order), Ok(()));
    assert_eq!(check(0, &order), Err(E_FORMAT));
    let mismatch = Table {
        callback_order: Some(Pair { a: 42, b: 100 }),
        ..order
    };
    assert_eq!(check(1, &mismatch), Err(E_FORMAT));
}

#[test]
fn a_service_has_exactly_one_provides_item_and_may_declare_pools() {
    assert_eq!(
        check(
            1,
            &Table {
                provides: ONE,
                ..KEEP
            }
        ),
        Ok(())
    );
    assert_eq!(check(1, &KEEP), Err(E_FORMAT));
    assert_eq!(
        check(
            1,
            &Table {
                provides: &[Pair { a: 7, b: 0 }, Pair { a: 8, b: 0 }],
                ..KEEP
            }
        ),
        Err(E_FORMAT)
    );
    // the pools and labels a service adds are its own: a module has none
    let pool = [dkheader::Resource::default()];
    let with_pool = Table {
        provides: ONE,
        resources: &pool,
        ..KEEP
    };
    assert_eq!(check(1, &with_pool), Ok(()));
    assert_eq!(
        check(
            0,
            &Table {
                resources: &pool,
                ..KEEP
            }
        ),
        Err(E_FORMAT)
    );
    let labels = [dkheader::Label {
        name: 1,
        text: *b"FX  ",
    }];
    assert_eq!(
        check(
            0,
            &Table {
                labels: &labels,
                ..KEEP
            }
        ),
        Err(E_FORMAT)
    );
}

#[test]
fn another_role_is_refused() {
    assert_eq!(
        check(
            3,
            &Table {
                provides: ONE,
                ..KEEP
            }
        ),
        Err(E_FORMAT)
    );
    assert_eq!(check(u32::MAX, &KEEP), Err(E_FORMAT));
}

#[test]
fn the_port_file_has_names_or_sites_one_provides_and_one_fw_and_no_item_of_a_service() {
    use dkheader::{NameRec, SiteRec};
    const NAMES: &[NameRec] = &[NameRec {
        hash: 1,
        addr: 0x100,
        n: 0,
        kind: 0,
        flags: 0,
    }];
    const SITES: &[SiteRec] = &[SiteRec {
        hash: 2,
        addr: 0x200,
        len: 6,
        kind: 0,
        flags: 0,
        check: [0; 8],
    }];
    let port = Table {
        provides: ONE,
        fw: &[[7; 8]],
        names: NAMES,
        sites: SITES,
        ..KEEP
    };
    assert_eq!(check(2, &port), Ok(()));
    assert_eq!(
        check(2, &Table { fw: &[], ..port }),
        Err(E_FORMAT),
        "a port file names its firmware"
    );
    assert_eq!(
        check(
            2,
            &Table {
                provides: &[],
                ..port
            }
        ),
        Err(E_FORMAT)
    );
    assert_eq!(
        check(
            2,
            &Table {
                hooks: &[Pair { a: 9, b: 4 }],
                ..port
            }
        ),
        Err(E_FORMAT)
    );
    assert_eq!(
        check(
            2,
            &Table {
                exports: &[Pair { a: 9, b: 4 }],
                ..port
            }
        ),
        Err(E_FORMAT)
    );
    // a port file without a name or a site says nothing about the firmware: refused
    assert_eq!(
        check(
            2,
            &Table {
                names: &[],
                sites: &[],
                ..port
            }
        ),
        Err(E_FORMAT)
    );
    // a module or a service holds none of the port's entries
    assert_eq!(
        check(
            0,
            &Table {
                names: NAMES,
                ..KEEP
            }
        ),
        Err(E_FORMAT)
    );
    assert_eq!(
        check(
            1,
            &Table {
                provides: ONE,
                sites: SITES,
                ..KEEP
            }
        ),
        Err(E_FORMAT)
    );
}

#[test]
fn only_a_module_carries_an_identity_actions_and_key_bindings() {
    use dkheader::{action_kind, category, module_type, ActionItem, Identity, KeyBindingItem};
    let identity = Identity::new(module_type::TOOL, category::TOOLS, "digikit");
    let actions = [ActionItem::new(1, 0x40, "Open", action_kind::TRIGGER, 0, 0).unwrap()];
    let bindings = [KeyBindingItem::new(1, 0x80, 12, 16)];
    for t in [
        Table {
            actions: &actions,
            ..KEEP
        },
        Table {
            key_bindings: &bindings,
            ..KEEP
        },
        Table { identity, ..KEEP },
    ] {
        assert_eq!(check(0, &t), Ok(()), "a content module may");
        assert_eq!(
            check(1, &Table { provides: ONE, ..t }),
            Err(E_FORMAT),
            "a service may not"
        );
        assert_eq!(
            check(
                2,
                &Table {
                    provides: ONE,
                    fw: &[[7; 8]],
                    ..t
                }
            ),
            Err(E_FORMAT),
            "the port file may not"
        );
    }
}
