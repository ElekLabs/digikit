//! The surface folders of the generated SDK files (docs/plans/sdk-surface-selection.md section 2). A surface is a folder, and a path names it:
//! `sdk/include/dk/<surface>/gen/` holds the generated C headers of one surface, `runtime/core/sdk/src/gen_sdk/<surface>/` its generated Rust
//! files, and what serves no single surface is in `shared` (the version, the key order, the limits, the record kinds, the log kinds, the
//! handle types, the imports aggregate, the table of import names). No file lists its surface.

use std::borrow::Cow;
use std::path::Path;

/// The folder of what serves no single surface.
pub(super) const SHARED: &str = "shared";

/// Generated files of a `gen` folder that another generator writes (not `render`): never orphans.
pub(super) const OTHER_GENERATORS: [&str; 1] = [
    // patchkit-gen's versiongen.rs, from the service manifests
    "runtime/core/sdk/src/gen_sdk/shared/service_versions.rs",
];

/// The C folder of the generated headers of `surface`; `shared` has them directly, since it holds nothing hand-written.
pub(super) fn c_dir(surface: &str) -> String {
    if surface == SHARED {
        format!("sdk/include/dk/{SHARED}")
    } else {
        format!("sdk/include/dk/{surface}/gen")
    }
}

/// The Rust folder of the generated files of `surface`, relative to the repository root.
pub(super) fn rust_dir(surface: &str) -> String {
    format!("runtime/core/sdk/src/gen_sdk/{surface}")
}

/// The surface of the imports of the service `svc`: the folder has the service's name, except `samples`, whose imports sit with the `sample` pool. A `-` of a
/// name is a `_` in the folder, which also names the Rust module and the C guard.
pub(super) fn of_service(svc: &str) -> Cow<'_, str> {
    match svc {
        "samples" => Cow::Borrowed("sample"),
        _ if svc.contains('-') => Cow::Owned(svc.replace('-', "_")),
        _ => Cow::Borrowed(svc),
    }
}

/// The surface of the contract `name` (`machine`, `fx`): the machines surface holds the machine contract.
pub(super) fn of_contract(name: &str) -> &str {
    if name == "machine" { "machines" } else { name }
}

/// The folders below `root` that hold only generated files, as they are on disk (a dropped surface leaves its folder, whose files are then orphans):
/// `dk/shared`, each `dk/<surface>/gen`, the folder `gen_sdk` and each folder below it.
pub(super) fn owned_dirs(root: &Path) -> Vec<String> {
    // `dk/gen` is the folder before the move: a branch that was rewritten keeps its old generated headers there, and `patchkit gen` removes them
    let mut v = vec![
        c_dir(SHARED),
        "sdk/include/dk/gen".to_string(),
        "sdk/include/dk/gen/imports".to_string(),
    ];
    let subdirs = |dir: &str| -> Vec<String> {
        let Ok(rd) = std::fs::read_dir(root.join(dir)) else {
            return vec![];
        };
        let mut names: Vec<String> = rd
            .flatten()
            .filter(|e| e.path().is_dir())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    };
    for s in subdirs("sdk/include/dk") {
        if s != SHARED && s != "gen" && root.join(c_dir(&s)).is_dir() {
            v.push(c_dir(&s));
        }
    }
    let gen_sdk = "runtime/core/sdk/src/gen_sdk";
    v.push(gen_sdk.to_string());
    for s in subdirs(gen_sdk) {
        v.push(format!("{gen_sdk}/{s}"));
    }
    v
}
