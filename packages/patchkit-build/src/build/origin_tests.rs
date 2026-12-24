//! Is the object file on disk the object of the sources? The sidecar is committed and the object is not, so a sidecar can be new beside an
//! old object (a merge, a checkout, a restore); only the origin note says what the file is.
use super::*;
use crate::dko::origin_path;

fn scratch(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("pk-origin-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// The text of an object of each kind, as far as the freshness check tells them apart (the toolchain record).
fn text_of(kind: &str, tag: &str) -> String {
    let toolchain = match kind {
        "sharc" => format!(
            ", \"toolchain\": {{\"selache_rev\": \"{}\"}}",
            sharc_obj::SELACHE_REV
        ),
        "rust" => ", \"toolchain\": {\"rustc\": \"nightly\"}".to_string(),
        _ => ", \"toolchain\": {\"gcc\": \"m68k\"}".to_string(),
    };
    format!("{{\"format\": 1, \"tag\": \"{tag}\"{toolchain}}}")
}

/// An object file with its committed sidecar naming `side` as the sources, and no origin note.
fn put(dir: &Path, kind: &str, tag: &str, side: &str) -> PathBuf {
    let file = dir.join(format!("{kind}.dko.json"));
    std::fs::write(&file, text_of(kind, tag)).unwrap();
    std::fs::write(
        provenance_path(&file).unwrap(),
        format!("{{\"source_sha256\": \"{side}\"}}"),
    )
    .unwrap();
    file
}

fn note(file: &Path, source: &str) {
    Origin::write(file, source, &std::fs::read(file).unwrap()).unwrap();
}

const KINDS: [&str; 3] = ["cf", "rust", "sharc"];

#[test]
fn a_new_sidecar_beside_an_old_object_is_not_current() {
    let dir = scratch("sidecar");
    for kind in KINDS {
        // the old object was built from sources `old`; a merge brought a sidecar that names `new` and left the object
        let file = put(&dir, kind, "old", "old");
        note(&file, "old");
        assert!(stored_current(&file, "old"), "{kind}");
        std::fs::write(
            provenance_path(&file).unwrap(),
            "{\"source_sha256\": \"new\"}",
        )
        .unwrap();
        assert!(!stored_current(&file, "new"), "{kind}");
        assert!(!settled(&file, "new", false), "{kind}");
    }
}

#[test]
fn a_file_without_a_note_is_unknown() {
    let dir = scratch("nonote");
    for kind in KINDS {
        // restored from a cache or copied by hand: the sidecar names the sources, nothing says the file is their build
        let file = put(&dir, kind, "x", "abc");
        assert!(!stored_current(&file, "abc"), "{kind}");
        assert!(!settled(&file, "abc", false), "{kind}");
    }
}

#[test]
fn a_note_of_another_file_is_unknown() {
    let dir = scratch("othernote");
    for kind in KINDS {
        let file = put(&dir, kind, "a", "abc");
        note(&file, "abc");
        assert!(stored_current(&file, "abc"), "{kind}");
        // another object's bytes under the same note
        std::fs::write(&file, text_of(kind, "b")).unwrap();
        assert!(!stored_current(&file, "abc"), "{kind}");
        // a note of other sources beside the right bytes
        std::fs::write(&file, text_of(kind, "a")).unwrap();
        note(&file, "other");
        assert!(!stored_current(&file, "abc"), "{kind}");
        // a note that does not parse
        std::fs::write(origin_path(&file).unwrap(), "{").unwrap();
        assert!(!stored_current(&file, "abc"), "{kind}");
    }
}

#[test]
fn a_current_object_is_judged_without_writing_anything() {
    let dir = scratch("quiet");
    let file = put(&dir, "sharc", "a", "abc");
    note(&file, "abc");
    let files = [
        file.clone(),
        provenance_path(&file).unwrap(),
        origin_path(&file).unwrap(),
    ];
    let before: Vec<_> = files
        .iter()
        .map(|f| std::fs::metadata(f).unwrap().modified().unwrap())
        .collect();
    std::thread::sleep(std::time::Duration::from_millis(20));
    assert!(object_unchanged(&file, "abc", false));
    let after: Vec<_> = files
        .iter()
        .map(|f| std::fs::metadata(f).unwrap().modified().unwrap())
        .collect();
    assert_eq!(before, after);
}

/// A scratch root with a core module whose one SHARC+ object is built in this process (no toolchain).
fn sharc_module(name: &str) -> (PathBuf, PathBuf) {
    let root = scratch(name);
    let dir = root.join("runtime/m");
    std::fs::create_dir_all(dir.join("src/dsp")).unwrap();
    std::fs::write(
        dir.join("module.toml"),
        "[module]\nid = \"core/m\"\ncategory = \"core\"\n\n[[object]]\npath = \"build/d.dko.json\"\nsources = [\"src/dsp/d.s\"]\n",
    )
    .unwrap();
    source(&dir, 7);
    (root, dir)
}

fn source(dir: &Path, value: u32) {
    std::fs::write(
        dir.join("src/dsp/d.s"),
        format!(".SECTION/PM seg_pmco;\n.GLOBAL _f;\n_f:\n    R0 = {value};\n    RTS;\n"),
    )
    .unwrap();
}

fn build(root: &Path, dir: &Path) -> Status {
    let opts = BuildOptions {
        root: root.to_path_buf(),
        ..Default::default()
    };
    build_module(dir, &opts).unwrap().objects[0].status
}

#[test]
fn a_build_makes_the_note_and_the_next_build_leaves_everything_alone() {
    let (root, dir) = sharc_module("build");
    let file = dir.join("build/d.dko.json");
    assert_eq!(build(&root, &dir), Status::Built);
    assert!(Origin::read(&file).is_some());
    let stamp = || {
        [
            file.clone(),
            provenance_path(&file).unwrap(),
            origin_path(&file).unwrap(),
        ]
        .map(|f| std::fs::metadata(f).unwrap().modified().unwrap())
    };
    let before = stamp();
    std::thread::sleep(std::time::Duration::from_millis(20));
    assert_eq!(build(&root, &dir), Status::Unchanged);
    assert_eq!(before, stamp());
}

#[test]
fn an_old_object_beside_a_new_sidecar_is_built_again() {
    let (root, dir) = sharc_module("merge");
    let file = dir.join("build/d.dko.json");
    assert_eq!(build(&root, &dir), Status::Built);
    let old = std::fs::read_to_string(&file).unwrap();
    source(&dir, 9);
    assert_eq!(build(&root, &dir), Status::Built);
    let new = std::fs::read_to_string(&file).unwrap();
    assert_ne!(old, new);
    // a checkout of the other commit: its sidecar (the committed file) is here, the object is the old build
    std::fs::write(&file, &old).unwrap();
    assert_eq!(build(&root, &dir), Status::Built);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), new);
}

#[test]
fn a_restored_object_without_a_note_is_built_again() {
    let (root, dir) = sharc_module("restore");
    let file = dir.join("build/d.dko.json");
    assert_eq!(build(&root, &dir), Status::Built);
    std::fs::remove_file(origin_path(&file).unwrap()).unwrap();
    assert_eq!(build(&root, &dir), Status::Built);
    assert!(Origin::read(&file).is_some());
}

#[test]
fn without_a_toolchain_the_error_names_the_object_the_wanted_hash_and_the_found_one() {
    let root = scratch("notool");
    let dir = root.join("runtime/fixture");
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::create_dir_all(dir.join("build")).unwrap();
    std::fs::write(
        dir.join("Cargo.toml"),
        "[package]\nname = \"fixture\"\nversion = \"0.0.0\"\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("Cargo.lock"),
        "version = 4\n\n[[package]]\nname = \"fixture\"\nversion = \"0.0.0\"\n",
    )
    .unwrap();
    std::fs::write(dir.join("src/lib.rs"), "// one\n").unwrap();
    std::fs::write(
        dir.join("module.toml"),
        "[module]\nid = \"core/fixture\"\ncategory = \"core\"\n\n[[object]]\npath = \"build/fixture.dko.json\"\nsources = [\"Cargo.toml\"]\n",
    )
    .unwrap();
    let m = manifest(&dir).unwrap();
    let o = m.built().next().unwrap();
    let want = source_hash(&Env::new(&root), &dir, o, &m, None).unwrap();
    // the sidecar names the sources now, the object is an old one left by a checkout
    let file = dir.join("build/fixture.dko.json");
    std::fs::write(&file, text_of("rust", "old")).unwrap();
    std::fs::write(
        provenance_path(&file).unwrap(),
        format!("{{\"source_sha256\": \"{want}\"}}"),
    )
    .unwrap();
    let opts = BuildOptions {
        root: root.clone(),
        ..Default::default()
    };
    let e = build_module(&dir, &opts).unwrap_err().to_string();
    assert!(
        e.contains("build/fixture.dko.json")
            && e.contains(&want)
            && e.contains("origin note")
            && e.contains("objects fetch")
            && e.contains("pk_toolchains codegen-gcc"),
        "{e}"
    );
    // the old file is still there, and nobody took it for the object
    assert_eq!(
        std::fs::read_to_string(&file).unwrap(),
        text_of("rust", "old")
    );
}

#[test]
fn a_missing_toolchain_is_one_message_with_the_way_out() {
    let dir = scratch("toolchain");
    let env = Env::new(&dir);
    let object = |src: &str| -> ObjectToml {
        toml::from_str(&format!(
            "path = \"build/o.dko.json\"\nsources = [\"{src}\"]"
        ))
        .unwrap()
    };
    // SHARC+ is assembled in the binary; ColdFire C needs the m68k toolchain, which this empty tools folder lacks
    assert_eq!(missing_toolchain(&env, &object("dsp/a.s")), None);
    let install = missing_toolchain(&env, &object("src/a.c")).unwrap();
    let file = put(&dir, "cf", "a", "abc");
    let e = crate::objstore::not_supplied(&file, "abc", install).to_string();
    for part in [
        "cf.dko.json",
        "sources abc",
        "without an origin note",
        "objects fetch",
        "wait for its run on main",
        "pk_toolchains m68k",
    ] {
        assert!(e.contains(part), "{part}: {e}");
    }
}
