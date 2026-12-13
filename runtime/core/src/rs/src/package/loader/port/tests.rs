use super::*;
use dkheader::{write_table, NameRec, Pair, Table, SITE_TAIL};
use std::vec;

fn site(hash: u32, addr: u32, len: u16, kind: u8, flags: u8) -> SiteRec {
    SiteRec {
        hash,
        addr,
        len,
        kind,
        flags,
        check: [0; 8],
    }
}

fn table() -> std::vec::Vec<u8> {
    let names = [
        NameRec {
            hash: 5,
            addr: 0x100,
            n: 0,
            kind: NAME_FW,
            flags: 0,
        },
        NameRec {
            hash: 6,
            addr: 0,
            n: 0,
            kind: NAME_FW,
            flags: FLAG_ABSENT,
        },
        NameRec {
            hash: 9,
            addr: 0x240,
            n: 1,
            kind: NAME_EXIT,
            flags: 0,
        },
    ];
    let sites = [
        site(7, 0x1000, 8, SITE_TAIL, 0),
        site(8, 0x2000, 6, SITE_RAW, 0),
        site(10, 0x3000, 10, SITE_STOCK, 0),
        site(11, 0, 0, SITE_RAW, FLAG_ABSENT),
    ];
    let t = Table {
        names: &names,
        sites: &sites,
        fw: &[[1; 8]],
        provides: &[Pair { a: 1, b: 2 }],
        ..Table::default()
    };
    let mut b = vec![0u8; dkheader::table_size(&t)];
    write_table(&t, &mut b).unwrap();
    b
}

#[test]
fn the_import_names_of_the_firmware_references_are_parsed() {
    assert_eq!(
        parse_import(b"dk_fw_0000beef"),
        Some(Ref::new(R_NAME, 0xbeef, 0))
    );
    assert_eq!(
        parse_import(b"dk_tail_deadbeef"),
        Some(Ref::new(R_TAIL, 0xdead_beef, 0))
    );
    assert_eq!(
        parse_import(b"dk_stock_00000001"),
        Some(Ref::new(R_STOCK, 1, 0))
    );
    assert_eq!(
        parse_import(b"dk_ret_00000002"),
        Some(Ref::new(R_RET, 2, 0))
    );
    assert_eq!(
        parse_import(b"dk_exit_00000003_0"),
        Some(Ref::new(R_EXIT, 3, 0))
    );
    assert_eq!(
        parse_import(b"dk_exit_00000003_12"),
        Some(Ref::new(R_EXIT, 3, 12))
    );
    // another name, upper-case digits, a short hash or a bad exit number is no reference
    for bad in [
        &b"dk_alloc"[..],
        b"dk_fw_0000BEEF",
        b"dk_fw_beef",
        b"dk_exit_00000003_",
        b"dk_exit_00000003_x",
        b"dk_exit_00000003_123",
        b"dk_exit_00000003",
        b"dk_tail_",
    ] {
        assert_eq!(parse_import(bad), None, "{:?}", std::str::from_utf8(bad));
    }
}

#[test]
fn a_name_resolves_to_its_address_to_zero_when_absent_and_is_refused_when_not_listed() {
    let b = table();
    let k = PackageHeader::parse(&b).unwrap();
    assert_eq!(
        lookup(&k, 0x4000, 16, Ref::new(R_NAME, 5, 0)),
        Lookup::Addr(0x100)
    );
    assert_eq!(
        lookup(&k, 0x4000, 16, Ref::new(R_NAME, 6, 0)),
        Lookup::Absent
    );
    assert_eq!(
        lookup(&k, 0x4000, 16, Ref::new(R_NAME, 99, 0)),
        Lookup::Unlisted(99)
    );
    // a name is not an exit and an exit is not a name
    assert_eq!(
        lookup(&k, 0x4000, 16, Ref::new(R_EXIT, 5, 0)),
        Lookup::Unlisted(5)
    );
    assert_eq!(
        lookup(&k, 0x4000, 16, Ref::new(R_EXIT, 9, 1)),
        Lookup::Addr(0x240)
    );
    assert_eq!(
        lookup(&k, 0x4000, 16, Ref::new(R_EXIT, 9, 2)),
        Lookup::Unlisted(9)
    );
}

/// A relay site has no copy: its recipe builds the tail into its pool entry, and the copies of the sites around it follow each other.
#[test]
fn a_relay_site_has_no_copy_in_the_bss_and_its_mode_carries_the_recipe_builder() {
    use dkheader::{TailRec, TailRecipe, TailStep, FLAG_RELAY};
    let sites = [
        site(7, 0x1000, 8, SITE_TAIL, 0),
        site(8, 0x2000, 6, SITE_TAIL, FLAG_RELAY),
        site(10, 0x3000, 10, SITE_STOCK, 0),
    ];
    let recipe = TailRecipe::new(
        &[TailStep::JsrAbs(0x4000_0010), TailStep::JmpAbs(0x4000_0020)],
        6,
    )
    .unwrap();
    let tails = [TailRec { hash: 8, recipe }];
    let t = Table {
        sites: &sites,
        tails: &tails,
        fw: &[[1; 8]],
        provides: &[Pair { a: 1, b: 2 }],
        ..Table::default()
    };
    let mut b = vec![0u8; dkheader::table_size(&t)];
    write_table(&t, &mut b).unwrap();
    let k = PackageHeader::parse(&b).unwrap();
    // the plain sites are copied one behind the other; the relay site takes no bss and has no `dk_tail_` address
    assert_eq!(tail_off(&k, 16, 7), Some(16));
    assert_eq!(tail_off(&k, 16, 8), None);
    assert_eq!(tail_off(&k, 16, 10), Some(16 + 14));
    assert_eq!(tails_total(&k), 14 + 16);
    let s8 = k.find_site(8).unwrap();
    assert_eq!(
        hook_mode(&k, &s8),
        Ok(HookMode::Relay {
            tail: TailBuild::new(recipe),
            policy: dkheader::RelayPolicy::Single,
        })
    );
    // the stock check still covers it
    assert!(checks_stock(&s8) && !copies(&s8));
}

#[test]
fn the_copies_follow_the_image_in_sites_order_and_raw_and_absent_sites_have_none() {
    let b = table();
    let k = PackageHeader::parse(&b).unwrap();
    // site 7: 8 + 6 bytes at the image's end; site 10 behind it
    assert_eq!(tail_off(&k, 16, 7), Some(16));
    assert_eq!(tail_off(&k, 16, 10), Some(16 + 14));
    assert_eq!(tail_off(&k, 16, 8), None);
    assert_eq!(tail_off(&k, 16, 11), None);
    assert_eq!(tails_total(&k), 14 + 16);
    assert_eq!(
        lookup(&k, 0x4000, 16, Ref::new(R_TAIL, 7, 0)),
        Lookup::Addr(0x4010)
    );
    assert_eq!(
        lookup(&k, 0x4000, 16, Ref::new(R_STOCK, 10, 0)),
        Lookup::Addr(0x4000 + 30)
    );
    assert_eq!(
        lookup(&k, 0x4000, 16, Ref::new(R_TAIL, 8, 0)),
        Lookup::Unlisted(8),
        "a raw site has no copy"
    );
    assert_eq!(
        lookup(&k, 0x4000, 16, Ref::new(R_TAIL, 11, 0)),
        Lookup::Absent
    );
    assert_eq!(
        lookup(&k, 0x4000, 16, Ref::new(R_TAIL, 77, 0)),
        Lookup::Unlisted(77)
    );
    // the return stub is the first word of the image, for every listed site
    assert_eq!(
        lookup(&k, 0x4000, 16, Ref::new(R_RET, 8, 0)),
        Lookup::Addr(0x4000)
    );
    assert_eq!(
        lookup(&k, 0x4000, 16, Ref::new(R_RET, 11, 0)),
        Lookup::Absent
    );
}

#[test]
fn a_site_the_runtime_can_use_has_whole_instructions_a_known_kind_a_policy_only_on_a_relay_site_and_no_reserved_bit(
) {
    assert!(site_ok(&site(1, 0, 6, SITE_RAW, 0)));
    assert!(site_ok(&site(1, 0, 64, SITE_TAIL, 0)));
    // the policy bits sit beside the context and the relay bit: a chain or all relay site is usable
    for policy in [0b01 << 4, 0b10 << 4] {
        assert!(site_ok(&site(
            1,
            0,
            6,
            SITE_TAIL,
            FLAG_RELAY | (1 << 1) | policy
        )));
    }
    for bad in [
        site(1, 0, 4, 0, 0),
        site(1, 0, 7, 0, 0),
        site(1, 0, 66, 0, 0),
        site(1, 0, 6, 3, 0),
        site(1, 0, 6, 0, 0x10),
        site(1, 0, 6, SITE_TAIL, 0x40),
        site(1, 0, 6, SITE_TAIL, FLAG_RELAY | FLAG_POLICY_MASK),
    ] {
        assert!(!site_ok(&bad), "{bad:?}");
    }
}
