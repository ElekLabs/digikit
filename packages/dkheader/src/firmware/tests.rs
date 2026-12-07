extern crate std;
use super::*;
#[allow(unused_imports)]
use crate::table::{BOOT_TABLE_MAX, ENTRY_HEAD, HEAD, MAGIC, VERSION};
#[allow(unused_imports)]
use crate::table_fixtures::*;
#[allow(unused_imports)]
use crate::*;
#[allow(unused_imports)]
use std::{vec, vec::Vec};

#[test]
fn an_fw_item_round_trips() {
    let id = [0x12, 0x34, 0x56, 0x78, 0x9a, 0xbc, 0xde, 0xf0];
    let stock = [1u8, 2, 3, 4, 5, 6];
    let binds = [
        Bind {
            site: 5,
            addr: 0x1234,
            tramp: 0x20,
            stock: &stock,
        },
        Bind {
            site: 6,
            addr: 0x5678,
            tramp: 0x40,
            stock: &[],
        },
    ];
    let t = Table {
        fw: &[id],
        bind: &binds,
        ..Table::default()
    };
    let out = written(&t);
    let k = PackageHeader::parse(&out).unwrap();
    // FW follows BIND, as the tags run
    assert_eq!((k.fw_count(), k.fw(0), k.fw(1)), (1, Some(id), None));
    assert_eq!(&out[out.len() - 8..], &id);
    assert_eq!(k.bind_count(), 2);
    let b0 = k.bind(0).unwrap();
    assert_eq!((b0.site, b0.addr, b0.len, b0.tramp), (5, 0x1234, 6, 0x20));
    assert_eq!(b0.stock, &stock);
    let b1 = k.bind(1).unwrap();
    assert_eq!((b1.site, b1.addr, b1.len, b1.tramp), (6, 0x5678, 0, 0x40));
    assert!(b1.stock.is_empty());
    assert!(k.bind(2).is_none());
    // without FW: no entry, no bytes
    let none = written(&Table {
        bind: &binds,
        ..Table::default()
    });
    let k = PackageHeader::parse(&none).unwrap();
    assert_eq!((k.fw_count(), k.fw(0)), (0, None));
}

#[test]
fn the_port_entries_are_read_back() {
    let names = [
        NameRec {
            hash: 5,
            addr: 0x100,
            n: 0,
            kind: NAME_FW,
            flags: 0,
        },
        NameRec {
            hash: 9,
            addr: 0x200,
            n: 2,
            kind: NAME_EXIT,
            flags: 0,
        },
        NameRec {
            hash: 9,
            addr: 0,
            n: 3,
            kind: NAME_EXIT,
            flags: FLAG_ABSENT,
        },
    ];
    let sites = [SiteRec {
        hash: 7,
        addr: 0x1000,
        len: 8,
        kind: SITE_TAIL,
        flags: 0,
        check: [1, 2, 3, 4, 5, 6, 7, 8],
    }];
    let t = Table {
        names: &names,
        sites: &sites,
        fw: &[[9; 8]],
        provides: &[Pair { a: 1, b: 2 }],
        ..Table::default()
    };
    let b = written(&t);
    let k = PackageHeader::parse(&b).unwrap();
    assert_eq!(
        (k.version(), k.name_count(), k.site_count()),
        (VERSION, 3, 1)
    );
    assert_eq!(k.find_name(NAME_FW, 5, 0), Some(names[0]));
    assert_eq!(k.find_name(NAME_EXIT, 9, 3), Some(names[2]));
    assert_eq!(k.find_name(NAME_EXIT, 9, 1), None);
    assert_eq!(k.find_name(NAME_FW, 9, 0), None);
    assert_eq!(k.find_site(7), Some(sites[0]));
    assert_eq!(k.find_site(8), None);
    // a size that does not fit the item width is refused
    assert_eq!(
        PackageHeader::parse(&raw(VERSION, &[(tag::SITES, 1, &[0u8; 12])])).unwrap_err(),
        HeaderError::Size
    );
    assert_eq!(
        PackageHeader::parse(&raw(VERSION, &[(tag::FWNAMES, 1, &[0u8; 8])])).unwrap_err(),
        HeaderError::Size
    );
}

#[test]
fn the_relay_flag_is_bit_3_clear_of_absent_and_context_and_round_trips() {
    assert_eq!(FLAG_RELAY, 0b1000);
    assert_eq!(FLAG_RELAY & (FLAG_ABSENT | FLAG_CTX_MASK | 0xf0), 0);
    // the context reads the same with the relay bit set
    assert_eq!(
        site_context(FLAG_RELAY | CTX_IRQ << FLAG_CTX_SHIFT),
        CTX_IRQ
    );
    let sites = [SiteRec {
        hash: 1,
        addr: 0x2000,
        len: 8,
        kind: SITE_TAIL,
        flags: FLAG_RELAY | CTX_IRQ << FLAG_CTX_SHIFT,
        check: [0; 8],
    }];
    let t = Table {
        sites: &sites,
        fw: &[[9; 8]],
        provides: &[Pair { a: 1, b: 2 }],
        ..Table::default()
    };
    let mut b = vec![0u8; table_size(&t)];
    write_table(&t, &mut b).unwrap();
    let k = PackageHeader::parse(&b).unwrap();
    assert_eq!(k.find_site(1), Some(sites[0]));
}

#[test]
fn the_site_context_sits_in_flag_bits_1_and_2_and_zero_means_task() {
    // no context in the flags, an absent site and an unassigned value all read as task (the safe default)
    assert_eq!(site_context(0), CTX_TASK);
    assert_eq!(site_context(FLAG_ABSENT), CTX_TASK);
    assert_eq!(site_context(3 << FLAG_CTX_SHIFT), CTX_IRQ);
    assert_eq!(site_context(CTX_UI << FLAG_CTX_SHIFT), CTX_UI);
    assert_eq!(
        site_context(CTX_ABOVE_UI << FLAG_CTX_SHIFT | FLAG_ABSENT),
        CTX_ABOVE_UI
    );
    // the context stays clear of bit 0 (absent) and of bits 4 and up, which the runtime rejects (fixups)
    assert_eq!(FLAG_CTX_MASK & (FLAG_ABSENT | 0xf0), 0);
    // and it survives the table round trip with the other fields
    let sites = [SiteRec {
        hash: 1,
        addr: 0x2000,
        len: 6,
        kind: SITE_RAW,
        flags: CTX_UI << FLAG_CTX_SHIFT,
        check: [0; 8],
    }];
    let t = Table {
        sites: &sites,
        fw: &[[9; 8]],
        provides: &[Pair { a: 1, b: 2 }],
        ..Table::default()
    };
    let mut b = vec![0u8; table_size(&t)];
    write_table(&t, &mut b).unwrap();
    let k = PackageHeader::parse(&b).unwrap();
    assert_eq!(site_context(k.find_site(1).unwrap().flags), CTX_UI);
}

#[test]
fn a_bind_entry_with_leftover_or_missing_bytes_is_refused_at_parse() {
    // one item with 4 stock bytes: head 16 + 4
    let mut item = vec![0u8; 20];
    item[8..12].copy_from_slice(&4u32.to_be_bytes());
    assert!(PackageHeader::parse(&raw(VERSION, &[(tag::BIND, 1, &item)])).is_ok());
    let mut more = item.clone();
    more.extend_from_slice(&[0; 4]); // leftover bytes
    assert_eq!(
        PackageHeader::parse(&raw(VERSION, &[(tag::BIND, 1, &more)])).unwrap_err(),
        HeaderError::Size
    );
    // the count says 2 items, the payload holds one
    assert_eq!(
        PackageHeader::parse(&raw(VERSION, &[(tag::BIND, 2, &item)])).unwrap_err(),
        HeaderError::Size
    );
    // the stock length reaches past the entry
    let mut short = item.clone();
    short[8..12].copy_from_slice(&8u32.to_be_bytes());
    assert_eq!(
        PackageHeader::parse(&raw(VERSION, &[(tag::BIND, 1, &short)])).unwrap_err(),
        HeaderError::Size
    );
    // more stock bytes than the limit
    let mut big = vec![0u8; BIND_HEAD + 68];
    big[8..12].copy_from_slice(&68u32.to_be_bytes());
    assert_eq!(
        PackageHeader::parse(&raw(VERSION, &[(tag::BIND, 1, &big)])).unwrap_err(),
        HeaderError::Count
    );
}

#[test]
fn a_tail_item_round_trips_and_a_recipe_the_entry_cannot_hold_is_not_written() {
    let seq = TailRecipe::new(
        &[TailStep::JsrAbs(0x400d_6982), TailStep::JmpAbs(0x400d_821e)],
        6,
    )
    .unwrap();
    let plain = TailRecipe::new(&[TailStep::Copy { offset: 0, len: 8 }], 0).unwrap();
    let tails = [
        TailRec {
            hash: 3,
            recipe: seq,
        },
        TailRec {
            hash: 9,
            recipe: plain,
        },
    ];
    let t = Table {
        tails: &tails,
        fw: &[[9; 8]],
        provides: &[Pair { a: 1, b: 2 }],
        ..Table::default()
    };
    let mut b = vec![0u8; table_size(&t)];
    write_table(&t, &mut b).unwrap();
    let k = PackageHeader::parse(&b).unwrap();
    assert_eq!(k.tail_count(), 2);
    assert_eq!(k.find_tail(3), Some(tails[0]));
    assert_eq!(k.find_tail(9), Some(tails[1]));
    assert_eq!(k.find_tail(4), None);
    // a recipe item with an unknown step kind is a malformed file
    let at = b.windows(4).position(|w| w == 3u32.to_be_bytes()).unwrap();
    let mut bad = b.clone();
    bad[at + 8] = 9;
    assert!(PackageHeader::parse(&bad).is_err());
}

#[test]
fn the_relay_policy_sits_in_flag_bits_4_and_5_next_to_the_context_and_the_relay_bit() {
    for (policy, bits) in [
        (RelayPolicy::Single, 0),
        (RelayPolicy::Chain, 0x10),
        (RelayPolicy::All, 0x20),
    ] {
        assert_eq!(policy.flags(), bits);
        // the other flag bits do not disturb the policy and the policy does not disturb them
        let flags = FLAG_ABSENT | (CTX_IRQ << FLAG_CTX_SHIFT) | FLAG_RELAY | policy.flags();
        assert_eq!(RelayPolicy::from_flags(flags), Some(policy));
        assert_eq!(
            (site_context(flags), flags & FLAG_RELAY != 0),
            (CTX_IRQ, true)
        );
    }
    assert_eq!(
        RelayPolicy::from_flags(FLAG_POLICY_MASK),
        None,
        "3 is reserved"
    );
    assert_eq!(
        RelayPolicy::from_flags(0),
        Some(RelayPolicy::Single),
        "a flags byte that names no policy is single"
    );
    for policy in [RelayPolicy::Single, RelayPolicy::Chain, RelayPolicy::All] {
        assert_eq!(RelayPolicy::from_byte(policy as u8), Some(policy));
    }
    assert_eq!(RelayPolicy::from_byte(3), None);
    assert_eq!(RelayPolicy::parse("chain"), Some(RelayPolicy::Chain));
    assert_eq!(RelayPolicy::parse("many"), None);
    assert_eq!(
        (
            RelayPolicy::Single.word(),
            RelayPolicy::Chain.word(),
            RelayPolicy::All.word()
        ),
        (0, 1, 2)
    );
}
