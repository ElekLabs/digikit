use std::fs;

use super::folder;

#[test]
fn the_folder_stamp_follows_sources_and_conformance_cases_and_not_the_build() {
    let dir = std::env::temp_dir().join(format!("dsp-stamp-{}", std::process::id()));
    let write = |path: &str, text: &str| {
        let path = dir.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    };
    write("src/dsp/a.s", "one");
    let first = folder(&dir).unwrap();
    write("build/gen/out.json", "built");
    assert_eq!(folder(&dir).unwrap(), first);
    write("tests/rig/case.toml", "case");
    let cased = folder(&dir).unwrap();
    assert_ne!(cased, first);
    write("src/dsp/a.s", "two");
    assert_ne!(folder(&dir).unwrap(), cased);
    fs::remove_dir_all(dir).unwrap();
}
