//! Whether a service file says what its limits are: the pools it declares (`[[service.resource]]`), or `[service] pools = "none"` with the reason. A service that
//! says neither may keep a count of its own that no list shows and that refuses a module only after it loaded (docs/design/module-limits.md).

use std::path::Path;

/// The id the baseline (`tools/lint/service-pools-baseline.json`) lists a service by that says neither yet.
const ID: &str = "module.toml: pools";

/// What the service in `dir` lacks, as (id, line); empty for a service that says, and for a crate that is no service file.
pub(super) fn lacking(dir: &Path) -> Vec<(String, String)> {
    let Some(manifest) = std::fs::read_to_string(dir.join("dks/module.toml"))
        .ok()
        .and_then(|t| t.parse::<toml::Table>().ok())
    else {
        return vec![];
    };
    let service = manifest.get("service");
    let declares = service
        .and_then(|s| s.get("resource")?.as_array())
        .is_some_and(|r| !r.is_empty());
    if declares || service.is_some_and(|s| s.get("pools").is_some()) {
        return vec![];
    }
    vec![(
        ID.into(),
        "dks/module.toml declares no pool: add [[service.resource]], or [service] pools = \"none\" and pools_reason".into(),
    )]
}
