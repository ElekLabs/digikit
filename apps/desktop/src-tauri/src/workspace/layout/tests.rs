use super::*;
use serde_json::json;

fn workspace() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join(MANIFEST), "{}").unwrap();
    dir
}

#[test]
fn a_layout_is_written_and_read_back_and_leaves_no_temporary_file() {
    let dir = workspace();
    assert_eq!(read(dir.path()).unwrap(), None);
    let layout = json!({"version": 1, "dock": {"open": true}});
    write(dir.path(), &layout).unwrap();
    write(dir.path(), &layout).unwrap();
    assert_eq!(read(dir.path()).unwrap(), Some(layout));
    let mut names: Vec<_> = fs::read_dir(dir.path())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(names, [LAYOUT, MANIFEST]);
}

#[test]
fn a_folder_that_is_not_a_workspace_and_a_layout_that_is_too_large_are_refused() {
    let plain = tempfile::tempdir().unwrap();
    assert!(write(plain.path(), &json!({})).is_err());
    assert!(!plain.path().join(LAYOUT).exists());
    let dir = workspace();
    let large = json!({"x": "a".repeat(MAX_BYTES)});
    assert!(write(dir.path(), &large).is_err());
    assert!(!dir.path().join(LAYOUT).exists());
}

#[test]
fn a_file_that_is_not_json_reads_as_no_layout() {
    let dir = workspace();
    fs::write(dir.path().join(LAYOUT), "not json").unwrap();
    assert_eq!(read(dir.path()).unwrap(), None);
}

#[test]
fn a_copy_gives_the_new_folder_the_layout_and_without_one_copies_nothing() {
    let (from, to) = (workspace(), workspace());
    copy(from.path(), to.path()).unwrap();
    assert!(!to.path().join(LAYOUT).exists());
    write(from.path(), &json!({"version": 1})).unwrap();
    copy(from.path(), to.path()).unwrap();
    assert_eq!(read(to.path()).unwrap(), Some(json!({"version": 1})));
}
