use super::*;

const HEAD: &str = "[module]\nid = \"core/services/demo\"\nversion = \"0.1.0\"\nname = \"demo\"\ncategory = \"core\"\nrole = \"service\"\nservice = \"demo\"\ncallback_order = 10\ntype = \"raw\"\nauthor = \"digikit\"\nstatus = \"experimental\"\nsummary = \"s\"\nports = []\nrequires = []\nconflicts = []\n";

fn services(extra: &str) -> Vec<ServiceFile> {
    vec![
        crate::service_catalogue::parse(
            "services/demo/dks/module.toml",
            &format!("{HEAD}{extra}"),
            crate::resource::IMAGE_TABLES,
        )
            .unwrap()
            .unwrap(),
    ]
}

const FIXTURE: &str = "[[service.resource]]\nname = \"rows\"\nlimit = \"chain:slots.total\"\nlimit_kind = \"budget\"\nlabel = \"ROWS\"\ntitle = \"demo rows\"\nunit = \"rows\"\n[[service.resource]]\nname = \"cost\"\nlimit = 40\nlimit_kind = \"physical\"\ntitle = \"demo load\"\nunit = \"instructions\"\n[[service.record]]\nname = \"row\"\nkind = 21\nlen = 24\nclaims = { rows = 2 }\n";

fn sources(services: &[ServiceFile]) -> Sources<'_> {
    Sources {
        devices: vec![("dx".to_string(), 7, vec![("fx_slots".to_string(), 3)])],
        tables: vec![],
        services,
        core: vec![CorePool {
            pool: "core.arena".to_string(),
            title: "CPU memory".to_string(),
            label: Some("CPU".to_string()),
            limit_kind: "budget".to_string(),
            unit: "bytes".to_string(),
        }],
    }
}

#[test]
fn the_catalogue_lists_the_pools_of_fixture_manifests_with_their_sources() {
    let s = services(FIXTURE);
    let doc = build(&sources(&s)).unwrap();
    assert_eq!(doc["devices"]["dx"]["limits"]["fx_slots"], 3);
    assert_eq!(doc["core"][0]["id"], "core.arena");
    assert_eq!(doc["core"][0]["title"], "CPU memory");
    let svc = &doc["services"][0];
    assert_eq!(svc["service"], "demo");
    let rows = &svc["pools"][0];
    assert_eq!(rows["id"], "demo.rows");
    assert_eq!(rows["limit"], "chain:slots.total");
    assert_eq!(rows["limit_kind"], "budget");
    assert_eq!(rows["label"], "ROWS");
    assert_eq!(rows["title"], "demo rows");
    assert_eq!(rows["hash"], format!("{:#010x}", name_hash("rows")));
    assert_eq!(svc["pools"][1]["limit"], 40);
    assert_eq!(svc["records"][0]["claims"]["rows"], 2);
}

#[test]
fn platform_tables_of_the_platform_modules_are_listed_as_declared_and_their_absence_is_fine() {
    let s = services("");
    let none = build(&sources(&s)).unwrap();
    assert_eq!(none["tables"], json!([]));
    let mut src = sources(&s);
    src.tables.push(PlatformTable {
        module: "core/input".to_string(),
        fields: json!({"name": "key_subscribers", "capacity": 16}),
    });
    let doc = build(&src).unwrap();
    assert_eq!(doc["tables"][0]["module"], "core/input");
    assert_eq!(doc["tables"][0]["table"]["name"], "key_subscribers");
    let pool = doc["core"].as_array().unwrap().last().unwrap();
    assert_eq!(pool["id"], "core.table.key_subscribers");
    assert_eq!(
        pool["hash"],
        format!(
            "{:#010x}",
            name_hash("key_subscribers") ^ dkheader::TABLE_ROWS_OWNER
        ),
        "a table's pool is named as the runtime names it"
    );
}

#[test]
fn a_pool_with_no_unit_is_refused() {
    let s = services("[[service.resource]]\nname = \"rows\"\nlimit = 4\nlimit_kind = \"budget\"\n");
    let e = build(&sources(&s)).unwrap_err().0;
    assert!(e.contains("has no `unit`"), "{e}");
}

#[test]
fn a_pool_with_no_title_is_refused() {
    let s = services(
        "[[service.resource]]\nname = \"rows\"\nlimit = 4\nlimit_kind = \"budget\"\nunit = \"rows\"\n",
    );
    let e = build(&sources(&s)).unwrap_err().0;
    assert!(e.contains("has no `title`"), "{e}");
}

#[test]
fn the_typescript_lists_every_pool_by_its_hashes() {
    let s = services(FIXTURE);
    let ts = ts_text(&build(&sources(&s)).unwrap());
    assert!(ts.contains("id: 'core.arena',"), "{ts}");
    assert!(ts.contains("id: 'demo.rows',"), "{ts}");
    assert!(ts.contains(&format!("hash: {:#010x},", name_hash("rows"))));
    assert!(ts.contains("limit: 'chain:slots.total',"));
    assert!(ts.contains("limit: '40',"));
    assert!(ts.contains("title: 'CPU memory',"));
    assert!(ts.contains("aggregate: 'sum',"));
    assert!(ts.contains(&format!("[{:#010x}, 'demo'],", name_hash("demo"))));
}
