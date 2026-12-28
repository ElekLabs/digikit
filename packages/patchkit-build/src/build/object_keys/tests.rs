//! The guard of `patchkit_object::objstore::index::affects_objects`: a directory of `NEVER_AFFECT`, and the tests folder of a runtime or
//! service project, must lie outside everything an object build reads, or a change in it would leave a stale key standing.
use super::*;
use crate::build::test_source::TestSources;
use patchkit_object::objstore::index::{NEVER_AFFECT, in_project_tests};
use std::collections::BTreeSet;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

/// `p` with `.` and `..` applied, without touching the file system.
fn lexical(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            std::path::Component::ParentDir => {
                out.pop();
            }
            std::path::Component::CurDir => {}
            c => out.push(c),
        }
    }
    out
}

fn strings(v: &toml::Value, out: &mut Vec<String>) {
    match v {
        toml::Value::String(s) => out.push(s.clone()),
        toml::Value::Array(a) => a.iter().for_each(|v| strings(v, out)),
        toml::Value::Table(t) => t.values().for_each(|v| strings(v, out)),
        _ => {}
    }
}

/// The include and `#[path]` lines of the C, assembly and Rust files of a module or crate (not its build output or tests).
fn include_lines(dir: &Path, out: &mut Vec<(PathBuf, String)>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        let p = e.path();
        let name = e.file_name().to_string_lossy().into_owned();
        if p.is_dir() {
            if !matches!(name.as_str(), "build" | "target" | "node_modules" | "tests") {
                include_lines(&p, out);
            }
        } else if ["c", "h", "s", "inc", "rs"]
            .iter()
            .any(|x| name.ends_with(&format!(".{x}")))
            && let Ok(text) = std::fs::read_to_string(&p)
        {
            for l in text.lines().map(str::trim) {
                if l.starts_with("#include")
                    || l.starts_with(".include")
                    || l.contains("include_str!")
                    || l.contains("include_bytes!")
                    || l.starts_with("#[path")
                {
                    out.push((p.clone(), l.to_string()));
                }
            }
        }
    }
}

/// What the build of a core object reads outside the module folders, repository-relative with `/`: the crates of patchkit and of each Rust
/// source of a core module with their path dependencies, and the paths a module manifest names that leave its folder. A source that
/// includes a file of `packages/` by its include line fails the test (list its directory here when one does).
fn reads(root: &Path) -> Vec<String> {
    let rel = |p: &Path| {
        lexical(p)
            .strip_prefix(root)
            .map(|r| r.to_string_lossy().replace('\\', "/"))
            .unwrap_or_default()
    };
    let mut found: Vec<String> = vec![];
    let mut manifests = vec![root.join("packages/patchkit/Cargo.toml")];
    for tree in ["runtime", "services"] {
        for moddir in all_modules(root, Some(&root.join(tree))) {
            let m = manifest(&moddir).unwrap();
            if m.is_content() {
                continue;
            }
            for o in m.built().filter(|o| !o.sources.is_empty()) {
                if o.sources[0].ends_with("Cargo.toml") {
                    manifests.push(moddir.join(&o.sources[0]));
                }
            }
            let text = std::fs::read_to_string(moddir.join("module.toml")).unwrap();
            let mut names = vec![];
            strings(&toml::from_str::<toml::Value>(&text).unwrap(), &mut names);
            for n in names.iter().filter(|n| n.contains("..")) {
                let p = lexical(&moddir.join(n));
                if !p.starts_with(&moddir) {
                    found.push(rel(&p));
                }
            }
            let mut lines = vec![];
            include_lines(&moddir, &mut lines);
            for (file, l) in lines.iter().filter(|(_, l)| l.contains("packages/")) {
                found.push(format!("INCLUDE {}: {l}", file.display()));
            }
        }
    }
    for m in manifests {
        for c in super::rust::path_manifests(&m).unwrap() {
            found.push(rel(c.parent().unwrap()));
        }
    }
    found.sort();
    found.dedup();
    found
}

#[test]
fn no_directory_that_cannot_affect_objects_is_read_by_an_object_build() {
    let read = reads(&repo());
    assert!(
        read.iter().any(|r| r == "packages/emulator/coldfire")
            && read.iter().any(|r| r == "packages/patchkit"),
        "the closure was not found: {read:?}"
    );
    for never in NEVER_AFFECT.iter().filter(|n| n.ends_with('/')) {
        for r in &read {
            let dir = format!("{r}/");
            assert!(
                !dir.starts_with(never) && !never.starts_with(&dir),
                "{never} cannot affect objects, but the object build reads {r}"
            );
        }
    }
    assert!(
        !read.iter().any(|r| r.starts_with("INCLUDE ")),
        "a source includes a file of packages/: {read:?}"
    );
}

/// The files and lines through which a core object build reads from the tests folder of a project: a source or manifest path, a file of a
/// crate, an include line, or a `build.rs` whose code names `tests` and does not stop on a cross build.
fn reads_of_project_tests(root: &Path) -> Vec<String> {
    let inside = |p: &Path| {
        lexical(p)
            .strip_prefix(root)
            .is_ok_and(|r| in_project_tests(&r.to_string_lossy().replace('\\', "/")))
    };
    let env = Env::new(root);
    let mut found = vec![];
    let mut dirs = BTreeSet::new();
    let mut crates = BTreeSet::from([root.join("packages/patchkit/Cargo.toml")]);
    for tree in ["runtime", "services"] {
        for moddir in all_modules(root, Some(&root.join(tree))) {
            let m = manifest(&moddir).unwrap();
            if m.is_content() {
                continue;
            }
            dirs.insert(moddir.clone());
            let header = m.workbench_header(&env.root, &moddir).unwrap();
            for o in m.built().filter(|o| !o.sources.is_empty()) {
                let paths = m.source_paths(&moddir, o, header.as_ref());
                found.extend(
                    paths
                        .iter()
                        .filter(|p| inside(p))
                        .map(|p| p.display().to_string()),
                );
                if o.sources[0].ends_with("Cargo.toml") {
                    crates.insert(paths[0].clone());
                }
            }
            let text = std::fs::read_to_string(moddir.join("module.toml")).unwrap();
            let mut names = vec![];
            strings(&toml::from_str::<toml::Value>(&text).unwrap(), &mut names);
            found.extend(
                names
                    .iter()
                    .filter(|n| inside(&moddir.join(n)))
                    .map(|n| format!("{}: {n}", moddir.join("module.toml").display())),
            );
        }
    }
    for c in &crates {
        let files = super::rust::crate_files(c).unwrap();
        found.extend(
            files
                .iter()
                .filter(|p| inside(p))
                .map(|p| p.display().to_string()),
        );
        for m in super::rust::path_manifests(c).unwrap() {
            dirs.insert(m.parent().unwrap().to_path_buf());
        }
    }
    for dir in &dirs {
        // a build script of the host only (it returns when TARGET is not HOST) reaches no object
        if let Ok(script) = std::fs::read_to_string(dir.join("build.rs"))
            && script
                .lines()
                .any(|l| !l.trim_start().starts_with("//") && l.contains("tests"))
            && !script.contains(r#"env::var("TARGET") != std::env::var("HOST")"#)
        {
            found.push(dir.join("build.rs").display().to_string());
        }
        let mut lines = vec![];
        include_lines(dir, &mut lines);
        for (file, l) in &lines {
            let name = file.file_name().unwrap().to_string_lossy();
            if TestSources::get().is_test_file(&name) {
                continue;
            }
            // the quoted or bracketed path of the line
            let Some(path) = l.split(['"', '<', '>']).nth(1) else {
                continue;
            };
            if !path.split('/').any(|s| s == "tests") {
                continue;
            }
            // a path that is not beside the file is found through an include folder: it cannot be placed, so it fails
            let target = file.parent().unwrap().join(path);
            if inside(&target) || !lexical(&target).exists() {
                found.push(format!("{}: {l}", file.display()));
            }
        }
    }
    found
}

#[test]
fn no_object_build_reads_the_tests_folder_of_a_project() {
    assert_eq!(reads_of_project_tests(&repo()), Vec::<String>::new());
}
