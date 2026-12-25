use super::*;

fn table_of(hooks: &[ServiceHook]) -> Result<Table> {
    table(hooks, &[])
}

fn on(name: &str, entry: &str, devices: &[&str]) -> ServiceHook {
    ServiceHook {
        devices: devices.iter().map(|d| d.to_string()).collect(),
        ..hook(name, entry)
    }
}

fn built(features: &[&str], devices: &[&str]) -> ObjectRef {
    toml::from_str(&format!(
        "path = \"x.dko.json\"\nfeatures = {features:?}\ndevices = {devices:?}\n"
    ))
    .unwrap()
}

fn names(v: &Variant) -> Vec<&str> {
    v.words.iter().map(|(n, _)| n.as_str()).collect()
}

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
    let t = table_of(&[hook("b.site", "second"), hook("a.site", "first")]).unwrap();
    assert_eq!(t.entries, ["second", "first"]);
    assert_eq!(
        t.variants[0].words,
        [
            ("b.site".into(), "second".into()),
            ("a.site".into(), "first".into())
        ]
    );
}

#[test]
fn hooks_that_share_an_entry_declare_it_once() {
    let t = table_of(&[
        hook("a.site", "shared"),
        hook("b.site", "other"),
        hook("c.site", "shared"),
    ])
    .unwrap();
    assert_eq!(t.entries, ["shared", "other"]);
    assert_eq!(t.variants[0].words.len(), 3);
}

#[test]
fn optional_and_devices_do_not_change_the_table() {
    let mut a = hook("a.site", "e");
    a.optional = true;
    let mut b = hook("b.site", "f");
    b.devices = vec!["dn2".into()];
    assert_eq!(
        table_of(&[a, b]).unwrap(),
        table_of(&[hook("a.site", "e"), hook("b.site", "f")]).unwrap()
    );
}

#[test]
fn a_when_filter_is_refused() {
    let mut h = hook("a.site", "e");
    h.when = Some([("sample_pool".to_string(), "ddr".to_string())].into());
    let e = table_of(&[h.clone()]).unwrap_err().to_string();
    assert!(e.contains("a.site") && e.contains("`when`"), "{e}");
    assert!(render(&[h], &[]).is_err());
}

#[test]
fn the_rendered_file_is_rust_with_one_word_per_hook() {
    let text = render(&[hook("a.site", "e"), hook("b.site", "e")], &[]).unwrap();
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

#[test]
fn a_feature_built_object_takes_the_hooks_of_its_devices() {
    let hooks = [
        on("all.site", "a", &["dt2", "dn2", "st"]),
        on("pc.site", "b", &["dt2"]),
        on("st.site", "c", &["st"]),
        hook("any.site", "d"),
    ];
    let t = table(&hooks, &[built(&["peer"], &["st"]), built(&[], &[])]).unwrap();
    assert_eq!(t.entries, ["a", "b", "c", "d"]);
    assert_eq!(t.variants.len(), 2);
    assert_eq!(t.variants[0].features, ["peer"]);
    assert_eq!(names(&t.variants[0]), ["all.site", "st.site", "any.site"]);
    assert!(t.variants[1].features.is_empty());
    assert_eq!(names(&t.variants[1]), ["all.site", "pc.site", "any.site"]);
}

#[test]
fn a_feature_built_object_must_name_its_devices() {
    let e = table(&[hook("a.site", "e")], &[built(&["peer"], &[])])
        .unwrap_err()
        .to_string();
    assert!(e.contains("devices"), "{e}");
}

#[test]
fn the_variants_are_selected_by_cfg() {
    let hooks = [on("a.site", "e", &["dt2"]), on("b.site", "f", &["st"])];
    let text = render(&hooks, &[built(&["peer"], &["st"])]).unwrap();
    assert!(text.contains("#[cfg(feature = \"peer\")]"), "{text}");
    assert!(
        text.contains("#[cfg(not(any(feature = \"peer\")))]"),
        "{text}"
    );
    assert_eq!(text.matches("pub fn hook_words").count(), 2);
}

#[test]
fn an_entry_that_a_variant_leaves_out_may_be_unused_on_a_host() {
    let hooks = [on("a.site", "e", &["dt2"]), on("b.site", "f", &["st"])];
    let text = render(&hooks, &[built(&["peer"], &["st"])]).unwrap();
    assert_eq!(text.matches("allow(dead_code)").count(), 2, "{text}");
    let text = render(&hooks, &[]).unwrap();
    assert_eq!(text.matches("allow(dead_code)").count(), 0, "{text}");
}

#[test]
fn feature_objects_that_take_every_hook_share_one_table_without_cfg() {
    let hooks = [on("a.site", "e", &["dt2", "dn2"])];
    let t = table(
        &hooks,
        &[built(&["dt2"], &["dt2"]), built(&["dn2"], &["dn2"])],
    )
    .unwrap();
    assert_eq!(t.variants.len(), 1);
    assert!(t.variants[0].features.is_empty());
    assert_eq!(names(&t.variants[0]), ["a.site"]);
}
