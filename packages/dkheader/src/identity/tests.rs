extern crate std;
use super::*;
use crate::table::{ENTRY_HEAD, HEAD};
use crate::table_fixtures::*;
use crate::*;

fn id() -> Identity {
    Identity::new(module_type::FX, category::FX, "fadedlimes").unwrap()
}

#[test]
fn an_identity_is_a_type_a_category_and_an_author_that_round_trip_through_the_table() {
    let out = written(&Table {
        identity: Some(id()),
        ..Table::default()
    });
    assert_eq!(out.len(), HEAD + ENTRY_HEAD + IDENTITY_BYTES);
    assert_eq!(
        &out[HEAD + ENTRY_HEAD..][..4],
        &[module_type::FX, category::FX, 0, 0]
    );
    let read = PackageHeader::parse(&out).unwrap().identity().unwrap();
    assert_eq!(
        (read.kind(), read.category(), read.author()),
        (2, 2, "fadedlimes")
    );
}

#[test]
fn a_table_without_the_entry_has_no_identity() {
    let out = written(&Table::default());
    assert_eq!(PackageHeader::parse(&out).unwrap().identity(), None);
}

#[test]
fn an_author_of_16_characters_or_more_or_with_a_control_character_is_no_identity() {
    let (m, c) = (module_type::TOOL, category::TOOLS);
    assert!(Identity::new(m, c, "fifteen-chars-ok").is_none());
    assert!(Identity::new(m, c, "fifteen-chars-o").is_some());
    assert!(Identity::new(m, c, "").is_none());
    assert!(Identity::new(m, c, "tab\there").is_none());
    assert!(Identity::new(0, c, "a").is_none());
    assert!(Identity::new(module_type::NAMES.len() as u8 + 1, c, "a").is_none());
    assert!(Identity::new(m, category::NAMES.len() as u8 + 1, "a").is_none());
}

#[test]
fn a_stored_item_with_a_bad_type_author_or_reserved_half_word_is_refused_at_parse() {
    let out = written(&Table {
        identity: Some(id()),
        ..Table::default()
    });
    let at = HEAD + ENTRY_HEAD;
    for (off, v) in [(0, 0u8), (0, 9), (1, 9), (2, 1), (3, 1), (4, 0), (6, 0x07)] {
        let mut bad = out.clone();
        bad[at + off] = v;
        assert_eq!(
            PackageHeader::parse(&bad).err(),
            Some(HeaderError::Count),
            "{off} {v}"
        );
    }
    // the author field must end in a NUL
    let mut full = out.clone();
    full[at + 4..at + IDENTITY_BYTES].fill(b'x');
    assert_eq!(PackageHeader::parse(&full).err(), Some(HeaderError::Count));
}

#[test]
fn a_file_with_no_entry_is_given_the_identity_its_claims_suggest() {
    let claim = |pool: (u32, u32)| Claim {
        owner: pool.0,
        resource: pool.1,
        count: 1,
    };
    let of = |claims: &[Claim]| {
        let mut n = Needs::default();
        for c in claims {
            n.claim(c.owner, c.resource, c.count).unwrap();
        }
        let i = Identity::inferred(&n);
        (
            i.kind(),
            i.category(),
            std::string::String::from(i.author()),
        )
    };
    assert_eq!(
        of(&[claim(POOL_FX_SLOTS)]),
        (module_type::FX, category::FX, "".into())
    );
    assert_eq!(
        of(&[claim(POOL_MACHINE_ROWS)]),
        (module_type::MACHINE, category::MACHINES, "".into())
    );
    assert_eq!(of(&[]), (module_type::TOOL, category::TOOLS, "".into()));
    // effect slots win over machine rows, as the menu's old rule did
    assert_eq!(
        of(&[claim(POOL_MACHINE_ROWS), claim(POOL_FX_SLOTS)]).0,
        module_type::FX
    );
}

#[test]
fn a_type_or_category_name_the_declaration_does_not_list_is_none() {
    assert_eq!(type_of("lfo-shape"), Some(module_type::LFO_SHAPE));
    assert_eq!(type_of("machine"), Some(module_type::MACHINE));
    assert_eq!(type_of("machines"), None);
    assert_eq!(category_of("machines"), Some(category::MACHINES));
    assert_eq!(category_of("test"), Some(category::TEST));
    assert_eq!(category_of("machine"), None);
}

#[test]
fn a_name_of_1_to_19_printable_characters_round_trips_beside_the_identity() {
    let name = DisplayName::new("Frequency shifter").unwrap();
    let out = written(&Table {
        identity: Some(id()),
        display_name: Some(name),
        ..Table::default()
    });
    let header = PackageHeader::parse(&out).unwrap();
    assert_eq!(header.display_name().unwrap().text(), "Frequency shifter");
    assert_eq!(header.identity(), Some(id()));
}

#[test]
fn a_table_packed_before_the_name_still_reads_and_has_none() {
    let out = written(&Table {
        identity: Some(id()),
        ..Table::default()
    });
    let header = PackageHeader::parse(&out).unwrap();
    assert_eq!(header.display_name(), None);
    assert_eq!(header.identity(), Some(id()));
}

#[test]
fn an_empty_too_long_or_unprintable_name_is_no_name() {
    assert!(DisplayName::new("nineteen characters").is_some());
    for bad in [
        "",
        "twenty characters xy",
        "tab\there",
        "nul\0inside",
        "caf\u{e9}",
    ] {
        assert_eq!(DisplayName::new(bad), None, "{bad:?}");
    }
    // a stored item with no NUL, or with bytes behind it, is refused at parse
    let out = written(&Table {
        display_name: DisplayName::new("Ascend"),
        ..Table::default()
    });
    let at = HEAD + ENTRY_HEAD;
    for (off, v) in [(0, 0u8), (19, b'x'), (2, 0x07)] {
        let mut bad = out.clone();
        bad[at + off] = v;
        assert_eq!(
            PackageHeader::parse(&bad).err(),
            Some(HeaderError::Count),
            "{off} {v}"
        );
    }
}
