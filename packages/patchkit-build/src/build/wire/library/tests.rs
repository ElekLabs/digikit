//! The contract of every module's Workbench queries: the generator takes its schema, which holds the request, reply and struct sizes within the limits (`budget`). The modules
//! are found by their folder, so a new one is taken without a change here. The generated calls are checked in packages/patchkit/tests/workbench_queries.rs; an unknown method and
//! a request too long for the command are the runtime's (package/module_ui), one rule for every module.

use super::super::Queries;
use std::path::{Path, PathBuf};

fn folders(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return vec![];
    };
    entries
        .map(|e| e.unwrap().path())
        .filter(|p| p.is_dir())
        .collect()
}

#[test]
fn every_module_with_queries_is_within_the_limits() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let shipped = folders(&root.join("modules"))
        .into_iter()
        .flat_map(|kind| folders(&kind))
        .flat_map(|author| folders(&author));
    let fixtures = folders(&root.join("tests/fixtures/modules"));
    let mut found = 0;
    let mut refused = vec![];
    for module in shipped.chain(fixtures) {
        match Queries::read(&root, &module) {
            Ok(queries) => found += usize::from(queries.is_some()),
            Err(e) => refused.push(e.to_string()),
        }
    }
    assert!(refused.is_empty(), "{}", refused.join("\n"));
    assert!(found > 0, "no module with workbench/*.proto was found");
}
