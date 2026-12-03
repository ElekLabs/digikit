//! The pools of the machines service on each device: the `types` pool is the device's rows of the machine-type table (`machine_type_rows`), which a device whose DSP has no
//! voice rows still has (Syntakt: `machine_rows = 0`, `machine_type_rows = 16`). A limit on `machine_rows` refused every machine there (E_PLAN_FIT).
// device-literals: allow
use dkheader::{limit_src, name_hash};
use patchkit::service_decl::ServiceDecl;
use patchkit::service_pools;
use std::path::PathBuf;

fn types_limit_hash() -> u32 {
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../services/machines/dks/module.toml");
    let text = std::fs::read_to_string(path).unwrap();
    let manifest: toml::Table = toml::from_str(&text).unwrap();
    let decl: ServiceDecl = manifest["service"].clone().try_into().unwrap();
    let pools = service_pools::lower("machines", &decl).unwrap();
    let types = pools
        .resources
        .iter()
        .find(|r| r.name == name_hash("types"))
        .expect("the machines service declares `types`");
    assert_eq!(types.limit_src, limit_src::PROFILE);
    types.limit
}

#[test]
fn the_types_pool_limit_is_machine_type_rows_on_every_device() {
    let limit = types_limit_hash();
    assert_eq!(limit, name_hash("machine_type_rows"));
    for (device, values) in patchkit::devdata::profile_values() {
        let value = |key: &str| values.iter().find(|(k, _)| k == key).map(|(_, v)| *v);
        let types = values
            .iter()
            .find(|(k, _)| name_hash(k) == limit)
            .map(|(_, v)| *v);
        assert_eq!(
            types,
            value("machine_type_rows"),
            "{device}: the types pool limit"
        );
        assert!(
            types.unwrap_or(0) > 0,
            "{device}: a device with machine types has a types pool"
        );
    }
}
