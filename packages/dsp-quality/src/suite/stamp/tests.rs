use std::fs;

use super::{folder, planned};
use crate::plan::read_plans;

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
    // a DSP test file counts by its plans
    let before = folder(&dir).unwrap();
    write("tests/dsp/a.dsp.ts", "test");
    assert_eq!(folder(&dir).unwrap(), before);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn the_plan_stamp_follows_the_plans_of_the_module_alone() {
    let plans = |module: &str, limit: &str| {
        let text = format!(
            r#"[{{"schema":"dk.dsp-plan/1","name":"B","module":"{module}","device":"dn2","quick":true,"baseline":true,
                "cases":[{{"kind":"check","expect":[{{"check":"dc","level":"Clean","atMost":-50,"limit":"{limit}"}}]}}]}}]"#
        );
        read_plans(text.as_bytes()).unwrap()
    };
    let of = |module: &str, limit: &str| planned(&plans(module, limit), "a/b").unwrap();
    assert_ne!(of("a/b", "-50 dBFS"), of("a/b", "-40 dBFS"));
    assert_eq!(of("c/d", "-50 dBFS"), of("c/d", "-40 dBFS"));
}
