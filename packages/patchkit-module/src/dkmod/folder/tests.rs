use super::*;
use crate::dkmod::pack;
use crate::dkmod::pack::tests::files;

fn put(dir: &Path, rel: &str) {
    let p = dir.join(rel);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, "old").unwrap();
}

/// A module folder with its own test and an old source, replaced by the demo package plus `extra` files.
fn replaced(extra: &[&str]) -> (tempfile::TempDir, BTreeMap<String, Vec<u8>>) {
    let tmp = tempfile::tempdir().unwrap();
    for rel in ["tests/mine.toml", "src/dsp/old.s", "OLD.md"] {
        put(tmp.path(), rel);
    }
    let mut of_package = files();
    for rel in extra {
        of_package.insert((*rel).into(), b"new".to_vec());
    }
    let pkg = Dkmod::read(&pack(&of_package, None).unwrap()).unwrap();
    replace_module(&pkg, tmp.path()).unwrap();
    (tmp, of_package)
}

#[test]
fn replace_keeps_the_tests_of_the_folder_and_drops_the_other_old_files() {
    let (tmp, of_package) = replaced(&[]);
    assert_eq!(
        std::fs::read(tmp.path().join("tests/mine.toml")).unwrap(),
        b"old"
    );
    assert!(!tmp.path().join("src/dsp/old.s").exists() && !tmp.path().join("OLD.md").exists());
    assert_eq!(module_files(tmp.path()).unwrap(), of_package);
}

#[test]
fn a_package_with_tests_replaces_the_tests_of_the_folder() {
    let (tmp, _) = replaced(&["tests/theirs.toml"]);
    assert!(!tmp.path().join("tests/mine.toml").exists());
    assert_eq!(
        std::fs::read(tmp.path().join("tests/theirs.toml")).unwrap(),
        b"new"
    );
}
