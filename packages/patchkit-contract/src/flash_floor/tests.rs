use super::*;

#[test]
fn a_written_record_reads_back_and_a_second_write_replaces_it() {
    let record = FlashFloor {
        floor: "0.21.7".into(),
        offered: "0.21.8".into(),
        table: "5.13".into(),
        hash: "ab".into(),
        offer: Some("A fix for the \"safe\" screen.".into()),
        reason: None,
    };
    let floors = FlashFloors::from([("dt2".to_string(), record)]);
    let base = "[spans]\npolls = 4\n";
    let once = rewrite(base, &floors);
    assert_eq!(rewrite(&once, &floors), once);
    assert!(once.starts_with(base));
    let mut decl = Decl::from_files(BTreeMap::<String, String>::new(), Vec::<(String, String)>::new());
    decl.set(FILE, once);
    assert_eq!(read(&decl).unwrap(), floors);
}
