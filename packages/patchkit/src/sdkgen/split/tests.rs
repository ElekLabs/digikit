use super::*;

const SAMPLE: &str = "# the contract\n\n[runtime]\nversion = \"0.1.0\"\n\n[[import]]\nname = \"b\"\nservice = \"ui\"\n\n[[import]]\nname = \"a\"\n\n[[import]]\nname = \"c\"\nservice = \"ui\"\n\n[protocol]\nversion = 1\n\n[protocol.bulk.flags]\nx = 1\n\n[[service]]\nname = \"s\"\n";

#[test]
fn a_split_reads_back_as_the_same_document_with_the_imports_in_order() {
    let decl = split(SAMPLE).unwrap();
    let files: Vec<&str> = decl.files().map(|f| f.0).collect();
    assert_eq!(
        files,
        [
            "imports/helpers.toml",
            "imports/order.toml",
            "imports/ui.toml",
            "protocol/bulk.toml",
            "protocol/version.toml",
            "services.toml",
            "version.toml"
        ]
    );
    let back: toml::Table = decl.text().unwrap().parse().unwrap();
    let names: Vec<&str> = back["import"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["b", "a", "c"]);
}

#[test]
fn an_import_missing_from_the_order_is_refused() {
    let mut decl = split(SAMPLE).unwrap();
    decl.set(IMPORT_ORDER, "order = [\"b\", \"a\"]\n".into());
    assert!(decl.text().unwrap_err().0.contains("c is not in"));
}
