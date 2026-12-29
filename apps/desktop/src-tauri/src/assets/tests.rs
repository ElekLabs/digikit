use super::*;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("digi-assets-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write(path: &Path, bytes: &[u8]) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

/// A state file of `group` as the builder with this process's pid and `started` writes it.
fn mark(root: &Path, group: &str, state: &str, started: &str) {
    let json = serde_json::json!({ "state": state, "pid": std::process::id(), "started": started });
    write(
        &root.join(format!("out/native/run/wb-assets-{group}.json")),
        json.to_string().as_bytes(),
    );
}

fn own_start() -> String {
    started(u64::from(std::process::id())).unwrap()
}

#[cfg(unix)]
#[test]
fn a_building_group_holds_back_only_its_own_assets() {
    let root = scratch("building");
    write(&root.join("apps/web/public/patchkit.wasm"), b"p");
    write(&root.join("dist/gcc-wasm/as.wasm"), b"a");
    mark(&root, "compiler", "building", &own_start());
    let assets = Assets::new(None, Some(root.clone()));
    assert!(assets.file("wasm/patchkit.wasm").is_ok());
    let err = assets.file("gcc-wasm/as.wasm").unwrap_err();
    assert!(err.contains("still building"), "{err}");
    assert_eq!(assets.status().compiler, GroupStatus::Building);
    assert_eq!(assets.status().app, GroupStatus::Ready);
    std::fs::remove_dir_all(&root).unwrap();
}

#[cfg(unix)]
#[test]
fn a_pid_with_another_start_time_is_stale() {
    let root = scratch("stale");
    write(&root.join("dist/gcc-wasm/as.wasm"), b"a");
    mark(&root, "compiler", "building", "Thu Jan  1 00:00:00 1970");
    let assets = Assets::new(None, Some(root.clone()));
    assert!(assets.file("gcc-wasm/as.wasm").is_ok());
    assert_eq!(assets.status().compiler, GroupStatus::Ready);
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_failed_group_reports_the_log_for_a_missing_file_only() {
    let root = scratch("failed");
    write(&root.join("dist/gcc-wasm/as.wasm"), b"a");
    mark(&root, "compiler", "failed", "");
    let assets = Assets::new(None, Some(root.clone()));
    assert!(assets.file("gcc-wasm/as.wasm").is_ok());
    let err = assets.file("gcc-wasm/cc1.wasm").unwrap_err();
    assert!(err.contains("failed") && err.contains(LOG), "{err}");
    assert_eq!(assets.status().compiler, GroupStatus::Failed { log: LOG });
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_missing_group_says_what_to_run() {
    let root = scratch("missing");
    // left over from another build
    write(&root.join("dist/gcc-wasm/cc1.wasm"), b"c");
    mark(&root, "compiler", "missing", "");
    let assets = Assets::new(None, Some(root.clone()));
    assert_eq!(assets.status().compiler, GroupStatus::Missing);
    let err = assets.file("gcc-wasm/cc1.wasm").unwrap_err();
    assert!(err.contains("mise run wb:compiler"), "{err}");
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_zombie_has_no_start_time() {
    assert_eq!(start_in_ps("Z    Thu Dec 25 10:00:00 2026\n"), None);
    assert_eq!(
        start_in_ps("S+   Thu Dec 25 10:00:00 2026\n").as_deref(),
        Some("Thu Dec 25 10:00:00 2026")
    );
}

#[cfg(unix)]
#[test]
fn a_live_build_process_without_its_builder_is_building() {
    let root = scratch("orphan");
    let json = serde_json::json!({
        "state": "building", "pid": std::process::id(), "started": "gone",
        "child": { "pid": std::process::id(), "started": own_start() },
    });
    write(
        &root.join("out/native/run/wb-assets-app.json"),
        json.to_string().as_bytes(),
    );
    assert_eq!(
        Assets::new(None, Some(root.clone())).status().app,
        GroupStatus::Building
    );
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn every_asset_name_has_a_group() {
    for (name, _, group) in TABLE {
        let expected = if name.starts_with("gcc-wasm/") {
            Group::Compiler
        } else {
            Group::App
        };
        assert_eq!(group, expected, "{name}");
    }
    assert_eq!(lookup("services/dn2").unwrap().1, Group::App);
}

#[test]
fn a_bundled_asset_wins_over_the_checkout() {
    let dir = scratch("bundled");
    let (resources, root) = (dir.join("res"), dir.join("root"));
    write(&root.join("dist/gcc-wasm/as.wasm"), b"checkout");
    let assets = Assets::new(Some(resources.clone()), Some(root.clone()));
    // not bundled: the checkout's
    assert_eq!(
        assets.file("gcc-wasm/as.wasm").unwrap(),
        root.join("dist/gcc-wasm/as.wasm")
    );
    write(&resources.join("gcc-wasm/as.wasm"), b"bundled");
    assert_eq!(
        assets.file("gcc-wasm/as.wasm").unwrap(),
        resources.join("gcc-wasm/as.wasm")
    );
    // a bundle alone serves it, folders too
    write(&resources.join("services/dn2/fx.dks"), b"x");
    let bundle = Assets::new(Some(resources.clone()), None);
    assert_eq!(
        bundle.dir("services/dn2").unwrap(),
        resources.join("services/dn2")
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_checkout_serves_what_the_table_maps() {
    let root = scratch("checkout");
    write(&root.join("apps/web/public/patchkit.wasm"), b"p");
    write(&root.join("dist/gcc-wasm-inputs/inputs.bin"), b"i");
    std::fs::create_dir_all(root.join("dist/modules/dt2")).unwrap();
    std::fs::create_dir_all(root.join("dist/ports")).unwrap();
    let assets = Assets::new(None, Some(root.clone()));
    assert_eq!(
        assets.file("wasm/patchkit.wasm").unwrap(),
        root.join("apps/web/public/patchkit.wasm")
    );
    assert_eq!(
        assets.file("gcc-wasm/inputs.bin").unwrap(),
        root.join("dist/gcc-wasm-inputs/inputs.bin")
    );
    assert_eq!(
        assets.dir("services/dt2").unwrap(),
        root.join("dist/modules/dt2")
    );
    assert_eq!(assets.dir("ports").unwrap(), root.join("dist/ports"));
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn only_the_listed_names_are_served() {
    let root = scratch("unknown");
    let assets = Assets::new(None, Some(root.clone()));
    for bad in [
        "../cc1.wasm",
        "dist/gcc-wasm/cc1.wasm",
        "/etc/passwd",
        "",
        "gcc-wasm/cc2.wasm",
        "services",
        "services/",
        "services/../x",
        "services/DN2",
    ] {
        let err = assets.file(bad).unwrap_err();
        assert!(err.starts_with("not an asset"), "{bad}: {err}");
    }
    std::fs::remove_dir_all(&root).unwrap();
}

#[test]
fn a_missing_asset_says_how_to_build_it() {
    let root = scratch("never-built");
    let assets = Assets::new(None, Some(root.clone()));
    let err = assets.file("gcc-wasm/cc1.wasm").unwrap_err();
    assert!(
        err.contains("not built") && err.contains("mise run wb:compiler"),
        "{err}"
    );
    let err = assets.file("wasm/dkprof.wasm").unwrap_err();
    assert!(err.contains("mise run wb:assets"), "{err}");
    let err = assets.dir("ports").unwrap_err();
    assert!(err.contains("mise run wb:assets"), "{err}");
    let none = Assets::new(None, None);
    assert!(
        none.file("wasm/dkprof.wasm")
            .unwrap_err()
            .contains("no checkout")
    );
    std::fs::remove_dir_all(&root).unwrap();
}
