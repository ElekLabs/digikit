use super::*;

#[test]
fn a_written_record_reads_back_and_a_second_write_replaces_it() {
    let record = FlashFloor {
        revision: 2,
        hash: "ab".into(),
        images: BTreeMap::from([("dt2-1.17".to_string(), "cd".to_string())]),
        reason: Some("a \"rename\"".into()),
    };
    let floors = FlashFloors::from([("dt2".to_string(), record)]);
    let base = "[spans]\npolls = 4\n";
    let once = rewrite(base, &floors);
    assert_eq!(rewrite(&once, &floors), once);
    assert!(once.starts_with(base));
    let mut decl = Decl::from_files(BTreeMap::<String, String>::new(), Vec::<(String, String)>::new());
    decl.set(FILE, once);
    assert_eq!(read(&decl).unwrap(), floors);
    assert_eq!(core_revision(&floors), 2);
}
