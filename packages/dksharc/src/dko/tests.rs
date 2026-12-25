use super::*;
use serde_json::Value;

/// The field names of `value`, sorted.
fn fields(value: &Value) -> Vec<&str> {
    let mut names: Vec<&str> = value
        .as_object()
        .expect("an object")
        .keys()
        .map(String::as_str)
        .collect();
    names.sort_unstable();
    names
}

fn must_be(value: &Value, names: &[&str]) {
    assert_eq!(
        fields(value),
        names,
        "the bytes of an object differ from generation {GENERATION}'s: raise GENERATION in dko.rs, then list the new fields here"
    );
}

// The samples name every field (no `..`), so a new one does not compile before it is listed here.
#[test]
fn a_sample_of_this_generation_has_exactly_these_fields() {
    let symbol = |section: Option<&str>, size| DkoSymbol {
        name: "s".into(),
        section: section.map(Into::into),
        value: 1,
        global: true,
        size,
    };
    let object = Dko {
        format: FORMAT,
        arch: "cf".into(),
        toolchain: [("gcc".to_string(), "1".to_string())].into(),
        sections: vec![DkoSection {
            name: ".text".into(),
            kind: "text".into(),
            align: 2,
            size: 2,
            hex: "4e75".into(),
        }],
        symbols: vec![symbol(Some(".text"), 2), symbol(None, 0)],
        relocs: vec![DkoReloc {
            section: ".text".into(),
            offset: 0,
            rtype: "cf.32".into(),
            symbol: "s".into(),
            addend: 0,
        }],
    };
    let v = serde_json::to_value(&object).unwrap();
    must_be(
        &v,
        &[
            "arch",
            "format",
            "relocs",
            "sections",
            "symbols",
            "toolchain",
        ],
    );
    must_be(&v["sections"][0], &["align", "hex", "kind", "name", "size"]);
    must_be(
        &v["symbols"][0],
        &["global", "name", "section", "size", "value"],
    );
    // a symbol with no size writes none
    must_be(&v["symbols"][1], &["global", "name", "section", "value"]);
    must_be(
        &v["relocs"][0],
        &["addend", "offset", "section", "symbol", "type"],
    );

    let provenance = |cflags: Option<&str>| {
        serde_json::to_value(Provenance {
            source_sha256: "0".into(),
            cflags: cflags.map(Into::into),
        })
        .unwrap()
    };
    must_be(&provenance(Some("-O2")), &["cflags", "source_sha256"]);
    must_be(&provenance(None), &["source_sha256"]);

    let names = serde_json::to_value(Names {
        format: "f".into(),
        object_sha256: "0".into(),
        sections: Default::default(),
    })
    .unwrap();
    must_be(&names, &["format", "object_sha256", "sections"]);
}
