use super::*;

#[test]
fn a_written_record_reads_back_and_a_second_write_replaces_it() {
    let record = CoreList {
        oldest: "f0".into(),
        cores: vec!["0.21.7".into(), "ab".into()],
        hash: "cd".into(),
        reason: Some("a \"rename\"".into()),
    };
    let lists = CoreLists::from([("dt2".to_string(), record)]);
    let base = "[spans]\npolls = 4\n";
    let once = rewrite(base, &lists);
    assert_eq!(rewrite(&once, &lists), once);
    assert!(once.starts_with(base));
    let mut decl = Decl::from_files(BTreeMap::<String, String>::new(), Vec::<(String, String)>::new());
    decl.set(FILE, once);
    assert_eq!(read(&decl).unwrap(), lists);
}
