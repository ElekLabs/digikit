//! Every source of a number against every way it can be there or not, on every runtime device and on a made-up one: the build refuses by name what a
//! device lacks, and takes 0 for a number.

use super::*;
use crate::resource::IMAGE_TABLES;

/// A made-up device: a number of each kind, one of them 0, and the tables `rows` (sized by `rows_key`) and `none` (which it says is 0).
fn device() -> DeviceLimits {
    DeviceLimits::new(
        "dx",
        "x.toml",
        [
            ("plain", 3),
            ("zero", 0),
            ("lab.widgets", 2),
            ("lab.zero", 0),
            ("sample_clients", 1),
            ("fx_slots", 3),
            ("send_slots", 0),
            ("rows_key", 4),
            ("no_rows", 0),
            ("none", 0),
        ],
    )
}

const TABLES: &[ImageTable<'static>] = &[
    ImageTable::new("rows", "dx", "rows_key", 1),
    ImageTable::new("none", "dx", "none", 1),
    ImageTable::new("unsized", "dx", "no_rows", 1),
    ImageTable::new("elsewhere", "dy", "rows_key", 1),
    ImageTable::new("two.places", "dx", "rows_key", 1),
];

fn declared(limit: &str) -> Resource {
    toml::from_str(&format!("name = \"a\"\nlimit = {limit}\n")).unwrap()
}

/// (the limit, the words the refusal has; empty: it is there, 0 included)
const CASES: &[(&str, &str)] = &[
    // a number of the manifest
    ("4", ""),
    ("0", ""),
    // a number of the device, read from the image's profile
    ("\"device:plain\"", ""),
    ("\"device:zero\"", ""),
    ("\"device:plian\"", "[limits] has no `plian`"),
    // one written into the file
    ("\"device:lab.widgets\"", ""),
    ("\"device:lab.zero\"", ""),
    ("\"device:lab.widgest\"", "[limits] has no `lab.widgest`"),
    ("\"device:sample_clients\"", ""),
    // a platform table
    ("\"device:rows\"", ""),
    ("\"device:none\"", ""),
    ("\"device:unsized\"", "`[limits] no_rows` gives it no rows"),
    ("\"device:elsewhere\"", "no platform module declares it for this device"),
    ("\"device:rosw\"", "[limits] has no `rosw`"),
    ("\"device:two.places\"", "in two places"),
    // a number of the chain file
    ("\"chain:slots.total\"", ""),
    ("\"chain:slots.send\"", ""),
];

#[test]
fn a_number_is_there_or_the_refusal_names_it() {
    for &(limit, words) in CASES {
        let got = declared(limit).require(&device(), TABLES);
        if words.is_empty() {
            got.unwrap_or_else(|e| panic!("{limit}: {e}"));
        } else {
            let e = got.expect_err(limit).0;
            assert!(e.contains(words), "{limit}: {e}");
            // the refusal of a name the device lacks names its file
            assert!(
                words == "in two places" || e.contains("devices/x.toml (dx)"),
                "{limit}: {e}"
            );
        }
    }
}

#[test]
fn a_chain_number_the_device_lacks_is_refused_too() {
    let bare = DeviceLimits::new("dx", "x.toml", [("plain", 1)]);
    let e = declared("\"chain:slots.total\"")
        .require(&bare, TABLES)
        .unwrap_err()
        .0;
    assert!(e.contains("[limits] has no `fx_slots`"), "{e}");
}

#[test]
fn a_scale_is_checked_like_a_limit() {
    let r: Resource =
        toml::from_str("name = \"a\"\naggregate = \"max\"\nscale = \"device:nope\"\n").unwrap();
    let e = r.require(&device(), TABLES).unwrap_err().0;
    assert!(e.contains("`nope`"), "{e}");
}

#[test]
fn every_runtime_device_has_each_source_and_refuses_a_name_it_lacks() {
    for short in crate::service_catalogue::runtime_devices() {
        let d = DeviceLimits::of(&short).unwrap();
        for limit in [
            "\"device:modules\"",
            "\"device:machine_types\"",
            "\"device:page_rows\"",
            "\"chain:slots.total\"",
            "\"chain:slots.send\"",
        ] {
            declared(limit)
                .require(&d, IMAGE_TABLES)
                .unwrap_or_else(|e| panic!("{short} {limit}: {e}"));
        }
        for limit in ["\"device:modulse\"", "\"device:lab.modules\""] {
            let e = declared(limit).require(&d, IMAGE_TABLES).unwrap_err().0;
            assert!(e.contains(&format!("({short})")), "{short}: {e}");
        }
    }
}

#[test]
fn a_table_named_like_a_device_number_is_sized_by_it() {
    let mut tables = crate::resource::PlatformTables::default();
    tables
        .add(
            "m.toml",
            "[module]\nid = \"core/m\"\n[[table]]\nname = \"page_rows\"\nlimit = \"other\"\n",
        )
        .unwrap();
    let runtime = vec!["dx".to_string()];
    let e = tables
        .image_tables(&runtime, &|n| n == "page_rows")
        .unwrap_err()
        .0;
    assert!(e.contains("two places"), "{e}");
}
