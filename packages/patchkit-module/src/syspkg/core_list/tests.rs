use super::*;

#[test]
fn a_written_record_reads_back() {
    let record = CoreList {
        oldest: "f0".into(),
        cores: vec!["0.21.7".into(), "ab".into()],
        hash: "cd".into(),
        reason: Some("a \"rename\"".into()),
    };
    let lists = CoreLists::from([("dt2".to_string(), record)]);
    assert_eq!(parse(&text(&lists)).unwrap(), lists);
}
