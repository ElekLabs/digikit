use super::*;

/// An empty directory of this test.
fn dir(name: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("sharc-library-file-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Stands for a hash: the first bytes.
fn head(bytes: &[u8]) -> [u8; 32] {
    let mut out = [0; 32];
    let n = bytes.len().min(32);
    out[..n].copy_from_slice(&bytes[..n]);
    out
}

fn load(path: &Path, during: impl FnOnce()) -> LibraryFile {
    LibraryFile::while_loading(path, || {
        during();
        Ok(((), path.to_path_buf()))
    })
    .unwrap()
    .1
}

fn replace(path: &Path, bytes: &[u8]) {
    let next = path.with_extension("next");
    std::fs::write(&next, bytes).unwrap();
    std::fs::rename(next, path).unwrap();
}

#[test]
fn a_file_replaced_after_the_load_is_not_the_one_hashed() {
    let path = dir("after").join("lib");
    std::fs::write(&path, b"old").unwrap();
    let library = load(&path, || {});
    replace(&path, b"new");
    assert_eq!(library.digest(head), Some(head(b"old")));
}

#[test]
fn a_file_replaced_during_the_load_or_rewritten_after_it_has_no_digest() {
    let root = dir("during");
    let path = root.join("lib");
    std::fs::write(&path, b"old").unwrap();
    assert_eq!(load(&path, || replace(&path, b"new")).digest(head), None);
    let library = load(&path, || {});
    std::fs::write(&path, b"longer").unwrap();
    assert_eq!(library.digest(head), None);
    // the loader took another file than the path's
    std::fs::write(root.join("other"), b"longer").unwrap();
    let (_, library) = LibraryFile::while_loading(&path, || Ok(((), root.join("other")))).unwrap();
    assert_eq!(library.digest(head), None);
}
