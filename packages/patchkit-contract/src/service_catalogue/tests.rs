use super::*;

const HEAD: &str = "[module]\nid = \"core/services/demo\"\nversion = \"0.1.0\"\nname = \"demo\"\ncategory = \"core\"\nrole = \"service\"\nservice = \"demo\"\ncallback_order = 10\ntype = \"raw\"\nauthor = \"digikit\"\nstatus = \"experimental\"\nsummary = \"s\"\nports = []\nrequires = []\nconflicts = []\n";

fn service(extra: &str) -> Result<Option<ServiceFile>> {
    parse(
        "services/demo/dks/module.toml",
        &format!("{HEAD}{extra}"),
        crate::resource::IMAGE_TABLES,
    )
}

#[test]
fn a_service_manifest_gives_its_records_and_pools() {
    let f = service(
        "[[service.resource]]\nname = \"rows\"\nlimit = \"chain:slots.total\"\nlimit_kind = \"budget\"\nunit = \"rows\"\n[[service.record]]\nname = \"row\"\nkind = 21\nlen = 24\nclaims = { rows = 2 }\n",
    )
    .unwrap()
    .expect("a service");
    assert_eq!(f.service, "demo");
    assert_eq!(f.version, "0.1.0");
    assert_eq!(f.decl.resource.len(), 1);
    assert_eq!(f.decl.record[0].claims["rows"], 2);
}

#[test]
fn a_module_that_is_no_service_is_not_one() {
    let text = HEAD.replace("role = \"service\"", "role = \"module\"");
    assert_eq!(parse("m/module.toml", &text, &[]).unwrap(), None);
}

#[test]
fn a_claim_on_a_pool_the_service_does_not_declare_is_refused() {
    let e =
        service("[[service.record]]\nname = \"row\"\nkind = 21\nlen = 24\nclaims = { rows = 1 }\n")
            .unwrap_err()
            .0;
    assert!(e.contains("claims \"rows\""), "{e}");
}

#[test]
fn a_record_of_a_bad_length_or_kind_is_refused() {
    for (kind, len) in [(0, 24), (21, 6), (21, 10)] {
        let e = service(&format!(
            "[[service.record]]\nname = \"row\"\nkind = {kind}\nlen = {len}\n"
        ))
        .unwrap_err()
        .0;
        assert!(
            e.contains("the kind is 0, or the length"),
            "{kind} {len}: {e}"
        );
    }
}

#[test]
fn only_a_mod_declaration_takes_the_generated_hooks() {
    assert!(declares_generated_hooks(
        "//! doc\nmod gen_hooks;\nmod hooks;\n"
    ));
    assert!(declares_generated_hooks(
        "    pub(crate) mod gen_hooks; // the table\n"
    ));
    assert!(!declares_generated_hooks(
        "// mod gen_hooks;\n//! see gen_hooks\nmod hooks;\n"
    ));
    assert!(!declares_generated_hooks(
        "hooks = [(\"a\", hooks::a)]\n// gen_hooks later\n"
    ));
}

#[test]
fn two_services_of_the_runtime_with_one_callback_order_are_refused() {
    let one = service("").unwrap().unwrap();
    let mut other = one.clone();
    other.path = "services/other/dks/module.toml".to_string();
    let refused = distinct_orders(&[one.clone(), other.clone()]).unwrap_err();
    assert!(
        refused.0.contains("callback_order 10 is taken by"),
        "{}",
        refused.0
    );
    other.callback_order = 11;
    assert!(distinct_orders(&[one.clone(), other.clone()]).is_ok());
    other.callback_order = one.callback_order;
    other.decl.test = true;
    assert!(distinct_orders(&[one, other]).is_ok());
}
