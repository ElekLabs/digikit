use super::*;

fn p(s: &str) -> Option<PathBuf> {
    Some(PathBuf::from(s))
}

#[test]
fn a_checkout_keeps_everything_under_out() {
    // the checkout wins even when the app folders are known
    let dirs = StateDirs::new(p("/repo"), p("/data"), p("/cache")).unwrap();
    assert_eq!(dirs.run(), PathBuf::from("/repo/out/native/run"));
    assert_eq!(
        dirs.diagnostics(),
        PathBuf::from("/repo/out/native/diagnostics")
    );
    assert_eq!(dirs.library(), PathBuf::from("/repo/out/modules"));
    assert_eq!(dirs.addrmap(), PathBuf::from("/repo/out/addrmap"));
    assert_eq!(dirs.runs(), PathBuf::from("/repo/out/runs"));
    assert_eq!(dirs.symbols(), PathBuf::from("/repo/out/firmware"));
    assert_eq!(
        dirs.runtime_cache(),
        PathBuf::from("/repo/out/runtime-cache")
    );
    assert_eq!(dirs.plusdrive(), PathBuf::from("/repo/out/plusdrive"));
}

#[test]
fn an_app_keeps_state_in_data_and_what_can_be_made_again_in_cache() {
    let dirs = StateDirs::new(None, p("/data"), p("/cache")).unwrap();
    assert_eq!(dirs.run(), PathBuf::from("/data/run"));
    assert_eq!(dirs.diagnostics(), PathBuf::from("/data/diagnostics"));
    assert_eq!(dirs.library(), PathBuf::from("/data/library"));
    assert_eq!(dirs.addrmap(), PathBuf::from("/data/addrmap"));
    assert_eq!(dirs.runs(), PathBuf::from("/data/runs"));
    assert_eq!(dirs.symbols(), PathBuf::from("/cache/firmware"));
    assert_eq!(dirs.runtime_cache(), PathBuf::from("/cache/runtime-cache"));
    assert_eq!(dirs.plusdrive(), PathBuf::from("/data/plusdrive"));
}

#[test]
fn without_a_checkout_both_app_folders_are_needed() {
    assert!(StateDirs::new(None, p("/data"), None).is_none());
    assert!(StateDirs::new(None, None, p("/cache")).is_none());
    assert!(StateDirs::new(None, None, None).is_none());
}

#[test]
fn the_old_sessions_folder_moves_to_workspaces_once_and_never_over_a_new_one() {
    let root = tempfile::tempdir().unwrap();
    let dirs = StateDirs::new(Some(root.path().to_path_buf()), None, None).unwrap();
    let old = root.path().join("out/native/sessions");
    std::fs::create_dir_all(old.join("unsaved")).unwrap();
    dirs.migrate_workspaces();
    assert!(dirs.workspaces().join("unsaved").is_dir() && !old.exists());

    // a second old folder is left alone while the new one exists
    std::fs::create_dir_all(&old).unwrap();
    dirs.migrate_workspaces();
    assert!(old.is_dir() && dirs.workspaces().join("unsaved").is_dir());
}
