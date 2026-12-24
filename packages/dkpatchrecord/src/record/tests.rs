use super::*;

#[test]
fn round_trip() {
    let r = Record {
        base_sha256: "ab".repeat(32),
        modules: vec!["core/fx@0.1.0".into(), "x/y@1".into()],
        repacks: vec![],
    };
    let e = r.encode().unwrap();
    assert_eq!(e.len() % 4, 0);
    assert_eq!(Record::decode(&e).unwrap(), r);
}

#[test]
fn repack_entries_round_trip_and_an_old_reader_stops_before_them() {
    let r = Record {
        base_sha256: "ab".repeat(32),
        modules: vec!["core/peer-image@0.1.0".into()],
        repacks: vec![Repack {
            role: "cf2".into(),
            module: "core/peer-image@0.1.0".into(),
            dest: 0x4f84f2c6,
            stage_end: 0x4f8af2c1,
            len: 383760,
            sha256: "cd".repeat(32),
        }],
    };
    let e = r.encode().unwrap();
    assert_eq!(e.len() % 4, 0);
    assert_eq!(Record::decode(&e).unwrap(), r);
    // the same record without the block is what every earlier encoder wrote: it decodes with no entries, and the block is
    // after the padded module list, where the earlier decoder stops
    let old = Record {
        repacks: vec![],
        ..r.clone()
    };
    let o = old.encode().unwrap();
    assert!(e.starts_with(&o));
    assert_eq!(Record::decode(&o).unwrap().repacks, []);
    assert!(
        Record::decode(&e[..e.len() - 8]).is_err(),
        "a cut block is refused"
    );
}
