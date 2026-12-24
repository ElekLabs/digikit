use super::*;

fn hook(name: &str, entry: &str) -> ServiceHook {
    ServiceHook {
        name: name.into(),
        entry: entry.into(),
        devices: vec![],
        when: None,
        optional: false,
    }
}

#[test]
fn the_table_keeps_the_order_of_the_manifest() {
    let t = table(&[hook("b.site", "second"), hook("a.site", "first")]).unwrap();
    assert_eq!(t.entries, ["second", "first"]);
    assert_eq!(
        t.words,
        [
            ("b.site".into(), "second".into()),
            ("a.site".into(), "first".into())
        ]
    );
}

#[test]
fn hooks_that_share_an_entry_declare_it_once() {
    let t = table(&[
        hook("a.site", "shared"),
        hook("b.site", "other"),
        hook("c.site", "shared"),
    ])
    .unwrap();
    assert_eq!(t.entries, ["shared", "other"]);
    assert_eq!(t.words.len(), 3);
}

#[test]
fn optional_and_devices_do_not_change_the_table() {
    let mut a = hook("a.site", "e");
    a.optional = true;
    let mut b = hook("b.site", "f");
    b.devices = vec!["dn2".into()];
    assert_eq!(
        table(&[a, b]).unwrap(),
        table(&[hook("a.site", "e"), hook("b.site", "f")]).unwrap()
    );
}

#[test]
fn a_when_filter_is_refused() {
    let mut h = hook("a.site", "e");
    h.when = Some([("sample_pool".to_string(), "ddr".to_string())].into());
    let e = table(&[h.clone()]).unwrap_err().to_string();
    assert!(e.contains("a.site") && e.contains("`when`"), "{e}");
    assert!(render(&[h]).is_err());
}

#[test]
fn the_rendered_file_is_rust_with_one_word_per_hook() {
    let text = render(&[hook("a.site", "e"), hook("b.site", "e")]).unwrap();
    let tree = syn::parse_file(&text).unwrap();
    let words = tree
        .items
        .iter()
        .find_map(|i| match i {
            syn::Item::Fn(f) if f.sig.ident == "hook_words" => Some(f),
            _ => None,
        })
        .expect("hook_words");
    let syn::Stmt::Expr(syn::Expr::Array(a), _) = &words.block.stmts[0] else {
        panic!("an array")
    };
    assert_eq!(a.elems.len(), 2);
}
