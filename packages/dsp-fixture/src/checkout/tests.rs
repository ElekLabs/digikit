use super::*;

#[cfg(unix)]
fn link(target: &Path, at: &Path) {
    std::os::unix::fs::symlink(target, at).unwrap();
}

#[cfg(unix)]
#[test]
fn a_lanes_symlinked_out_is_followed_once() {
    let main = tempfile::tempdir().unwrap();
    fs::create_dir_all(main.path().join("out/runs")).unwrap();
    let lane = tempfile::tempdir().unwrap();
    link(&main.path().join("out"), &lane.path().join("out"));
    let want = fs::canonicalize(main.path().join("out/runs")).unwrap();
    assert_eq!(runs_directory(lane.path(), false).unwrap(), want);
    assert_eq!(runs_directory(lane.path(), true).unwrap(), want);
}

#[test]
fn runs_are_made_when_asked_and_missing_otherwise() {
    let root = tempfile::tempdir().unwrap();
    assert!(runs_directory(root.path(), false).is_err());
    let runs = runs_directory(root.path(), true).unwrap();
    assert!(runs.is_dir());
}

#[test]
fn runs_must_be_a_directory() {
    let root = tempfile::tempdir().unwrap();
    fs::create_dir(root.path().join("out")).unwrap();
    fs::write(root.path().join("out/runs"), b"").unwrap();
    assert!(runs_directory(root.path(), false).is_err());
}
