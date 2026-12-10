use super::*;

#[test]
fn comments_above_a_header_go_with_it_and_array_rows_are_not_headers() {
    let text = "# opening\n\n# about a\n[a]\nrows = [\n    [1, 2],\n]\n\n# about b\n# more\n[[b.c]]\nname = \"x\"  # note\n";
    let c = chunks(text);
    assert_eq!(c.len(), 2);
    assert_eq!(c[0].path, ["a"]);
    assert_eq!(
        c[0].text,
        "# opening\n\n# about a\n[a]\nrows = [\n    [1, 2],\n]\n\n"
    );
    assert_eq!(c[1].path, ["b", "c"]);
    assert_eq!(c[1].name(), Some("x"));
    assert_eq!(c.iter().map(|c| c.text.as_str()).collect::<String>(), text);
}
