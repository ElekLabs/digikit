use super::*;

fn decl(toml: &str) -> ServiceDecl {
    toml::from_str(toml).unwrap()
}

fn check(toml: &str) -> Result<()> {
    decl(toml).validate("test/svc", &|k| match k {
        "rows" => vec![],
        _ => vec!["devices/x.toml (dx)".into()],
    })
}

fn refused(toml: &str, needle: &str) {
    let e = check(toml).unwrap_err().to_string();
    assert!(e.contains(needle), "{e:?} lacks {needle:?}");
}

#[test]
fn the_plan_example_is_accepted() {
    check(
        r#"
[[resource]]
name = "effect_slots"
limit = "chain:slots.total"
[[resource]]
name = "fx_cost"
draws_from = "core.dsp_cost"
aggregate = "sum"
[[resource]]
name = "voice_cost"
aggregate = "max"
scale = 8
draws_from = "fx_cost"
[[resource]]
name = "late"
limit = "device:lfo_waves"
[[record]]
name = "effect"
kind = 1
len = 0x1a4
"#,
    )
    .unwrap();
}

#[test]
fn names_and_kinds_are_unique() {
    refused(
        "[[resource]]\nname = \"a\"\n[[resource]]\nname = \"a\"\n",
        "declared twice",
    );
    refused(
        "[[record]]\nname = \"a\"\nkind = 1\nlen = 8\n[[record]]\nname = \"a\"\nkind = 2\nlen = 8\n",
        "declared twice",
    );
    refused(
        "[[record]]\nname = \"a\"\nkind = 1\nlen = 8\n[[record]]\nname = \"b\"\nkind = 1\nlen = 8\n",
        "kind 1 is used twice",
    );
}

#[test]
fn a_kind_is_sixteen_bits() {
    assert!(
        toml::from_str::<ServiceDecl>("[[record]]\nname = \"a\"\nkind = 65536\nlen = 4\n").is_err()
    );
}

#[test]
fn a_device_name_is_a_table_or_a_number_of_every_device() {
    refused(
        "[[resource]]\nname = \"a\"\nlimit = \"device:nope\"\n",
        "no number `nope` in devices/x.toml (dx)",
    );
    refused(
        "[[resource]]\nname = \"a\"\naggregate = \"max\"\nscale = \"device:nope\"\n",
        "no number `nope`",
    );
    check("[[resource]]\nname = \"a\"\nlimit = \"device:page_rows\"\n").unwrap();
}

#[test]
fn draws_from_resolves() {
    refused(
        "[[resource]]\nname = \"a\"\ndraws_from = \"core.nothing\"\n",
        "draws_from",
    );
    refused(
        "[[resource]]\nname = \"a\"\ndraws_from = \"b\"\n",
        "draws_from",
    );
    refused(
        "[[resource]]\nname = \"a\"\ndraws_from = \"a\"\n",
        "draws_from",
    );
}

#[test]
fn scale_belongs_to_max() {
    refused(
        "[[resource]]\nname = \"a\"\nscale = 2\n",
        "`scale` belongs to",
    );
    refused(
        "[[resource]]\nname = \"a\"\naggregate = \"sum\"\nscale = 2\n",
        "`scale` belongs to",
    );
}

#[test]
fn unknown_fields_and_aggregates_are_refused() {
    assert!(toml::from_str::<ServiceDecl>("[[resource]]\nname = \"a\"\nlimt = 1\n").is_err());
    assert!(
        toml::from_str::<ServiceDecl>("[[resource]]\nname = \"a\"\naggregate = \"min\"\n").is_err()
    );
}

#[test]
fn rows_of_a_shared_table_are_declared_once_for_each_table_and_not_beside_a_table_limit() {
    check("[[uses]]\ntable = \"key_subscribers\"\nrows = 1\n").unwrap();
    refused(
        "[[uses]]\ntable = \"a\"\nrows = 1\n[[uses]]\ntable = \"a\"\nrows = 2\n",
        "declared twice",
    );
    refused("[[uses]]\ntable = \"a\"\nrows = 0\n", "at least 1");
    refused("[[uses]]\ntable = \"A b\"\nrows = 1\n", "lowercase ascii");
    refused(
        "[[resource]]\nname = \"p\"\nlimit = \"device:page_rows\"\n[[uses]]\ntable = \"page_rows\"\nrows = 1\n",
        "held whole or shared",
    );
    // another table's limit does not clash
    check("[[resource]]\nname = \"p\"\nlimit = \"device:lfo_waves\"\n[[uses]]\ntable = \"a\"\nrows = 1\n")
        .unwrap();
}
