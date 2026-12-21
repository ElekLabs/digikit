//! What the row of the `service!` call declares is what `dks/module.toml` declares.
use crate::provider_driver::Recipe;
use crate::service_run::ServiceRun;
use dkrt_sdk::records::KIND_FLAGS;

/// The kinds of the row, without the flags the generator adds, are the `[[service.record]]` entries of the manifest (kind and whole length).
pub fn the_kinds_match_the_manifest<R: Recipe>(run: &ServiceRun) {
    let mut row: Vec<(u32, u32)> = run
        .f
        .kinds
        .iter()
        .map(|k| (k.0, k.1 & !KIND_FLAGS))
        .collect();
    let mut manifest = run.manifest.kinds().to_vec();
    row.sort();
    manifest.sort();
    assert_eq!(
        row, manifest,
        "{}: the service! call and dks/module.toml declare other record kinds",
        run.f.name
    );
}
