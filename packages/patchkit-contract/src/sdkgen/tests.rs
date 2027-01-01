use super::*;

/// A root whose boundary files all hold TEXT.
fn root_with(text: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for rel in SVC_ABI_FILES {
        let path = dir.path().join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    dir
}

#[test]
fn a_rendered_boundary_file_is_hashed_as_rendered_not_as_it_lies_on_disk() {
    let rendered = vec![(
        STUB_INC_OUT.to_string(),
        "#define DK_SLOT_NEW 16\n".to_string(),
    )];
    let stale = root_with("stale\n");
    let one_run = svc_abi_of_run(stale.path(), &rendered, "tables\n").unwrap();

    // the same run once the files on disk are the ones it wrote
    let fresh = root_with("stale\n");
    std::fs::write(fresh.path().join(STUB_INC_OUT), &rendered[0].1).unwrap();
    std::fs::write(fresh.path().join(CORE_TABLES_OUT), "tables\n").unwrap();
    let settled = svc_abi_rs(fresh.path(), &[]).unwrap();

    assert_eq!(one_run, settled);
    assert_ne!(
        one_run,
        svc_abi_rs(stale.path(), &[]).unwrap(),
        "the stub file is part of the hash"
    );
}
