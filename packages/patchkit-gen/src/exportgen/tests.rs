use super::*;

fn row(name: &str, wrapper: Option<&str>, internal: bool) -> ExportRow {
    ExportRow {
        name: name.into(),
        wrapper: wrapper.map(String::from),
        internal,
        args: vec![("a".into(), "u32".into())],
        ret: Some("u32".into()),
        build_fn: format!("{name}_impl"),
        fn_type: "SomeFn".into(),
    }
}

fn file(rows: Vec<ExportRow>) -> syn::File {
    let s = ServiceExports {
        service: "demo".into(),
        dks: "services/demo/dks".into(),
        rows,
    };
    syn::parse_file(&render(&s).unwrap()).unwrap()
}

fn fns(f: &syn::File) -> Vec<String> {
    f.items
        .iter()
        .filter_map(|i| match i {
            syn::Item::Fn(f) => Some(f.sig.ident.to_string()),
            _ => None,
        })
        .collect()
}

fn consts(f: &syn::File) -> usize {
    f.items
        .iter()
        .filter(|i| matches!(i, syn::Item::Const(_)))
        .count()
}

fn entries(f: &syn::File) -> usize {
    let list = f
        .items
        .iter()
        .find_map(|i| match i {
            syn::Item::Fn(f) if f.sig.ident == "exports" => Some(f),
            _ => None,
        })
        .expect("exports");
    let syn::Stmt::Expr(syn::Expr::Array(a), _) = &list.block.stmts[0] else {
        panic!("an array")
    };
    a.elems.len()
}

#[test]
fn a_pure_import_gets_a_wrapper_and_a_hand_written_one_does_not() {
    let f = file(vec![
        row("pure_a", None, false),
        row("by_hand", Some("wrap"), false),
    ]);
    assert_eq!(fns(&f), ["pure_a", "exports"]);
    assert_eq!(entries(&f), 2);
}

#[test]
fn every_import_is_type_checked_except_a_test_only_one() {
    let f = file(vec![
        row("a", None, false),
        row("b", None, true),
        row("c", Some("w"), false),
    ]);
    assert_eq!(consts(&f), 2);
    assert_eq!(entries(&f), 3);
}

#[test]
fn a_type_that_does_not_parse_is_an_error() {
    let mut r = row("a", None, false);
    r.ret = Some("not a type (".into());
    let s = ServiceExports {
        service: "demo".into(),
        dks: "d".into(),
        rows: vec![r],
    };
    assert!(render(&s).is_err());
}
