use super::*;
use dkheader::{PackageHeader, Table, table_size, write_table};

fn decl(toml: &str) -> ServiceDecl {
    toml::from_str(toml).unwrap()
}

fn lowered(toml: &str) -> Pools {
    lower("fx", &decl(toml), None).unwrap()
}

#[test]
fn a_profile_limit_with_a_label_is_the_hash_of_the_key_and_a_padded_text() {
    let p = lowered(
        "[[resource]]\nname = \"slots\"\nlimit = \"profile:fx_slots\"\nlimit_kind = \"format\"\nlabel = \"FX\"\n",
    );
    assert_eq!(
        p.resources,
        [Resource {
            name: name_hash("slots"),
            limit: name_hash("fx_slots"),
            limit_src: limit_src::PROFILE,
            aggregate: aggregate::SUM,
            scale_src: scale_src::NONE,
            limit_kind: limit_kind::FORMAT,
            scale: 0,
            draws_owner: 0,
            draws_name: 0,
        }]
    );
    assert_eq!(
        p.labels,
        [Label {
            name: name_hash("slots"),
            text: *b"FX  "
        }]
    );
}

#[test]
fn every_form_of_limit_has_its_source() {
    let of = |limit: &str| {
        lowered(&format!(
            "[[resource]]\nname = \"a\"\nlimit = {limit}\nlimit_kind = \"budget\"\n"
        ))
        .resources[0]
    };
    let n = of("16");
    assert_eq!((n.limit_src, n.limit), (limit_src::NUMBER, 16));
    let i = of("\"init\"");
    assert_eq!((i.limit_src, i.limit), (limit_src::INIT, 0));
    let t = of("\"table:machine_types\"");
    assert_eq!(
        (t.limit_src, t.limit),
        (limit_src::TABLE, name_hash("machine_types"))
    );
    // no limit: a number that means none
    let none = lowered("[[resource]]\nname = \"a\"\ndraws_from = \"core.dsp_cost\"\n").resources[0];
    assert_eq!(
        (none.limit_src, none.limit),
        (limit_src::NUMBER, LIMIT_NONE)
    );
}

#[test]
fn a_max_pool_scales_by_a_profile_key_and_draws_from_a_core_pool() {
    let p = lowered(
        "[[resource]]\nname = \"voice_cost\"\naggregate = \"max\"\nscale = \"profile:dsp_voices\"\ndraws_from = \"core.dsp_cost\"\n",
    );
    let r = p.resources[0];
    assert_eq!(
        (r.aggregate, r.scale_src, r.scale),
        (aggregate::MAX, scale_src::PROFILE, name_hash("dsp_voices"))
    );
    assert_eq!(
        (r.draws_owner, r.draws_name),
        (name_hash("core"), name_hash("dsp_cost"))
    );
    // a core draw of DSP time is physical without saying so
    assert_eq!(r.limit_kind, limit_kind::PHYSICAL);
    let n = lowered(
        "[[resource]]\nname = \"c\"\naggregate = \"max\"\nscale = 4\ndraws_from = \"core.dsp_cost\"\n",
    )
    .resources[0];
    assert_eq!((n.scale_src, n.scale), (scale_src::NUMBER, 4));
}

#[test]
fn a_pool_that_draws_from_a_sibling_names_this_service_as_the_owner() {
    let p = lowered(
        "[[resource]]\nname = \"a\"\nlimit = 4\nlimit_kind = \"slots\"\n[[resource]]\nname = \"b\"\ndraws_from = \"a\"\nlimit_kind = \"budget\"\n",
    );
    assert_eq!(
        (p.resources[1].draws_owner, p.resources[1].draws_name),
        (name_hash("fx"), name_hash("a"))
    );
    assert_eq!(p.resources[0].limit_kind, limit_kind::SLOTS);
}

/// A `device:` limit is a plain number in the file, so that an image whose profile lacks the key still has the limit.
#[test]
fn a_device_limit_is_the_number_of_the_device_the_file_is_packed_for() {
    let d = decl("[[resource]]\nname = \"slots\"\nlimit = \"device:fx_slots\"\nlimit_kind = \"budget\"\n");
    for device in ["dt2", "dn2"] {
        let n = patchkit_firmware::devdata::profile_value(device, "fx_slots").unwrap();
        let p = lower("fx", &d, Some(device)).unwrap();
        assert_eq!(
            (p.resources[0].limit_src, u64::from(p.resources[0].limit)),
            (limit_src::NUMBER, n),
            "{device}"
        );
    }
}

#[test]
fn a_device_limit_without_the_key_in_the_device_file_does_not_pack() {
    let d = decl("[[resource]]\nname = \"slots\"\nlimit = \"device:no_such_key\"\nlimit_kind = \"budget\"\n");
    let e = lower("fx", &d, Some("dt2")).unwrap_err();
    assert!(e.0.contains("no `no_such_key`"), "{e}");
}

#[test]
fn a_pool_must_say_why_its_limit_is_what_it_is() {
    let e = lower(
        "fx",
        &decl("[[resource]]\nname = \"slots\"\nlimit = 4\n"),
        None,
    )
    .unwrap_err();
    assert!(e.0.contains("`limit_kind` is required"), "{e}");
}

#[test]
fn a_limit_above_32_bits_is_refused() {
    let e = lower(
        "fx",
        &decl("[[resource]]\nname = \"a\"\nlimit = 4294967296\nlimit_kind = \"budget\"\n"),
        None,
    )
    .unwrap_err();
    assert!(e.0.contains("over 32 bits"), "{e}");
}

#[test]
fn the_items_survive_the_header_table() {
    let p = lowered(
        "[[resource]]\nname = \"slots\"\nlimit = \"profile:fx_slots\"\nlimit_kind = \"format\"\nlabel = \"FX\"\n[[resource]]\nname = \"cost\"\ndraws_from = \"core.dsp_cost\"\n",
    );
    let t = Table {
        resources: &p.resources,
        labels: &p.labels,
        ..Table::default()
    };
    let mut out = vec![0u8; table_size(&t)];
    write_table(&t, &mut out).unwrap();
    let k = PackageHeader::parse(&out).unwrap();
    assert!(k.resources().eq(p.resources.iter().copied()));
    assert!(k.labels().eq(p.labels.iter().copied()));
}

#[test]
fn rows_of_a_shared_table_are_uses_items_owned_by_the_table_marker_and_survive_the_header_table() {
    let p = lowered("[[uses]]\ntable = \"key_subscribers\"\nrows = 2\n");
    let claim = Claim {
        owner: dkheader::TABLE_ROWS_OWNER,
        resource: name_hash("key_subscribers"),
        count: 2,
    };
    assert_eq!(p.claims, [claim]);
    assert!(p.resources.is_empty());
    let t = Table {
        claims: &p.claims,
        ..Table::default()
    };
    let mut out = vec![0u8; table_size(&t)];
    write_table(&t, &mut out).unwrap();
    let k = PackageHeader::parse(&out).unwrap();
    assert!(k.claims().eq([claim]));
}
