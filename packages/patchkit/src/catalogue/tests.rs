use super::*;

const HEAD: &str = "[module]\nid = \"core/services/demo\"\nversion = \"0.1.0\"\nname = \"demo\"\ncategory = \"core\"\nrole = \"service\"\nservice = \"demo\"\ncallback_order = 10\ntype = \"raw\"\nauthor = \"digikit\"\nstatus = \"experimental\"\nsummary = \"s\"\nports = []\nrequires = []\nconflicts = []\n";

fn services(extra: &str) -> Vec<ServiceFile> {
    vec![
        crate::service_catalogue::parse("services/demo/dks/module.toml", &format!("{HEAD}{extra}"))
            .unwrap()
            .unwrap(),
    ]
}

const FIXTURE: &str = "[[service.resource]]\nname = \"rows\"\nlimit = \"profile:fx_slots\"\nlimit_kind = \"budget\"\nlabel = \"ROWS\"\nunit = \"rows\"\n[[service.resource]]\nname = \"cost\"\nlimit = 40\nlimit_kind = \"physical\"\nunit = \"instructions\"\n[[service.record]]\nname = \"row\"\nkind = 21\nlen = 24\nclaims = { rows = 2 }\n";

fn sources(services: &[ServiceFile]) -> Sources<'_> {
    Sources {
        devices: vec![("dx".to_string(), 7, vec![("fx_slots".to_string(), 3)])],
        tables: vec![],
        services,
        core: vec![CorePool {
            pool: "core.arena".to_string(),
            capacity: "ARENA".to_string(),
            capacity_id: 3,
            label: "CPU memory".to_string(),
            limit_kind: "budget".to_string(),
            unit: "bytes".to_string(),
        }],
        capacity: vec![("ROW_SLOTS".to_string(), 30, "demo.rows".to_string())],
    }
}

#[test]
fn the_catalogue_lists_the_pools_of_fixture_manifests_with_their_sources() {
    let s = services(FIXTURE);
    let doc = build(&sources(&s)).unwrap();
    assert_eq!(doc["devices"]["dx"]["limits"]["fx_slots"], 3);
    assert_eq!(doc["core"][0]["id"], "core.arena");
    assert_eq!(doc["core"][0]["capacity"]["id"], 3);
    let svc = &doc["services"][0];
    assert_eq!(svc["service"], "demo");
    let rows = &svc["pools"][0];
    assert_eq!(rows["id"], "demo.rows");
    assert_eq!(rows["limit"], "profile:fx_slots");
    assert_eq!(rows["limit_kind"], "budget");
    assert_eq!(rows["label"], "ROWS");
    assert_eq!(
        rows["capacity"]["id"], 30,
        "the CAPACITY v1 kind that reports the pool"
    );
    assert_eq!(rows["hash"], format!("{:#010x}", name_hash("rows")));
    assert_eq!(svc["pools"][1]["limit"], 40);
    assert_eq!(svc["pools"][1]["capacity"], Value::Null);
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
}

#[test]
fn a_pool_with_no_unit_is_refused() {
    let s = services("[[service.resource]]\nname = \"rows\"\nlimit = 4\nlimit_kind = \"budget\"\n");
    let e = build(&sources(&s)).unwrap_err().0;
    assert!(e.contains("has no `unit`"), "{e}");
}

#[test]
fn the_typescript_lists_every_pool_by_its_hashes() {
    let s = services(FIXTURE);
    let ts = ts_text(&build(&sources(&s)).unwrap());
    assert!(ts.contains("id: 'core.arena',"), "{ts}");
    assert!(ts.contains("id: 'demo.rows',"), "{ts}");
    assert!(ts.contains(&format!("hash: {:#010x},", name_hash("rows"))));
    assert!(ts.contains("limit: 'profile:fx_slots',"));
    assert!(ts.contains("limit: '40',"));
    assert!(ts.contains("capacityKind: 30,"));
}
