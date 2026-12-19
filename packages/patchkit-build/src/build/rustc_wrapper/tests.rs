use super::*;

fn s(a: &[&str]) -> Vec<String> {
    a.iter().map(|x| x.to_string()).collect()
}

fn unit(root: &str, host: &str, meta: &str) -> Vec<String> {
    s(&[
        "--crate-name",
        "core",
        "--edition=2021",
        &format!("{root}/core/src/lib.rs"),
        "--out-dir",
        &format!("{root}/target/deps"),
        "--target",
        &format!("{root}/m68k.json"),
        "-C",
        "opt-level=3",
        "-C",
        &format!("metadata={meta}"),
        "-C",
        &format!("extra-filename=-{meta}"),
        "-L",
        &format!("dependency={root}/target/deps"),
        "--extern",
        &format!("compiler_builtins={root}/target/libcb-{host}.rlib"),
        "--emit=dep-info,link",
        "--cfg",
        "feature=\"mem\"",
    ])
}

fn pkg() -> Package {
    Package {
        name: "core".into(),
        version: "0.0.0".into(),
        crate_name: "core".into(),
    }
}

fn metadata(a: &[String]) -> String {
    a.iter()
        .find_map(|x| x.strip_prefix("metadata="))
        .unwrap()
        .to_string()
}

#[test]
fn metadata_is_the_same_on_every_host_and_path() {
    let mac = rewrite(
        &unit("/Users/a/src/stage1", "aaa", "9f9f9f9f9f9f9f9f"),
        &pkg(),
    );
    let linux = rewrite(&unit("/work/tmp/stage2", "bbb", "1212121212121212"), &pkg());
    assert_eq!(metadata(&mac), metadata(&linux));
    assert_eq!(metadata(&mac).len(), 16);
    assert!(!metadata(&mac).contains('/'));
}

#[test]
fn only_metadata_changes_and_what_names_the_unit_still_counts() {
    let a = unit("/x", "h", "1");
    let r = rewrite(&a, &pkg());
    assert_eq!(r.len(), a.len());
    let changed: Vec<_> = a.iter().zip(&r).filter(|(x, y)| x != y).collect();
    assert_eq!(changed.len(), 1);
    assert!(r.iter().any(|x| x == "extra-filename=-1"));
    let other = Package {
        version: "0.1.0".into(),
        ..pkg()
    };
    assert_ne!(metadata(&rewrite(&a, &other)), metadata(&r));
    let mut cfg = a.clone();
    cfg.push("--cfg".into());
    cfg.push("x".into());
    assert_ne!(metadata(&rewrite(&cfg, &pkg())), metadata(&r));
}

#[test]
fn the_debug_info_level_does_not_name_the_unit() {
    let plain = unit("/x", "h", "1");
    let mut lines = plain.clone();
    lines.extend(s(&["-C", "debuginfo=line-tables-only"]));
    let mut joined = plain.clone();
    joined.push("-Cdebuginfo=1".into());
    let want = metadata(&rewrite(&plain, &pkg()));
    assert_eq!(metadata(&rewrite(&lines, &pkg())), want);
    assert_eq!(metadata(&rewrite(&joined, &pkg())), want);
    assert!(
        rewrite(&lines, &pkg())
            .iter()
            .any(|a| a == "debuginfo=line-tables-only")
    );
}

#[test]
fn host_units_and_probes_are_left_alone() {
    let mut host = unit("/x", "h", "1");
    let t = host.iter().position(|a| a == "--target").unwrap();
    host.drain(t..t + 2);
    assert_eq!(rewrite(&host, &pkg()), host);
    let probe = s(&["-vV"]);
    assert_eq!(rewrite(&probe, &pkg()), probe);
}
