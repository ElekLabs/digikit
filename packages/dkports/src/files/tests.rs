/// A scratch port folder with the given files (`port.toml` is given too).
fn scratch(tag: &str, files: &[(&str, &str)]) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("patchkit-port-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for (rel, text) in files {
        let f = dir.join(rel);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, text).unwrap();
    }
    dir
}

#[test]
fn a_missing_concern_file_is_an_error_naming_the_port_and_the_file_unless_the_caller_allows_it() {
    let dir = scratch(
        "missing",
        &[("port.toml", "[port]\n"), ("usb.toml", "x = 1\n")],
    );
    assert!(crate::files::concern_text(&dir, "usb").is_ok());
    let e = crate::files::concern_text(&dir, "dsp/fx").unwrap_err().0;
    assert!(
        e.contains("dsp/fx.toml is missing") && e.contains("patchkit-port-missing"),
        "{e}"
    );
    assert_eq!(
        crate::files::concern_text_opt(&dir, "dsp/fx").unwrap(),
        None
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_same_anchor_in_two_files_of_a_port_is_an_error_naming_both() {
    let a = "[[anchor]]\nname = \"cf.usb.value.a\"\naddr = 1\n";
    let dir = scratch(
        "dup",
        &[("port.toml", "[port]\n"), ("usb.toml", a), ("main.toml", a)],
    );
    let e = crate::files::port_text(&dir).unwrap_err().0;
    assert!(
        e.contains("anchor `cf.usb.value.a` is declared in main.toml and in usb.toml"),
        "{e}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
