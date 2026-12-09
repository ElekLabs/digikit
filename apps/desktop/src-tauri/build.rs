// A build script talks to cargo by printing `cargo:` lines to stdout: the one place the crate prints.
#![allow(
    clippy::disallowed_macros,
    reason = "cargo reads a build script's stdout"
)]

fn main() {
    tauri_build::build();
    symbol_port_fingerprints();
    own_crates();
    pgo_build();

    // Tauri embeds this in dev mode and merges it into .app bundles. The
    // workbench launcher also runs the unbundled custom-protocol executable.
    println!("cargo:rerun-if-changed=Info.plist");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") && !tauri_build::is_dev() {
        let path = std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap())
            .join("Info.plist");
        println!(
            "cargo:rustc-link-arg-bin=digikit=-Wl,-sectcreate,__TEXT,__info_plist,{}",
            path.display()
        );
    }
}

/// Record whether this binary is built with a PGO profile: its path in `DIGI_PGO_BUILD`, empty when there is none.
fn pgo_build() {
    println!("cargo:rerun-if-env-changed=CARGO_ENCODED_RUSTFLAGS");
    let flags = std::env::var("CARGO_ENCODED_RUSTFLAGS").unwrap_or_default();
    let profile = flags
        .split('\x1f')
        .find_map(|flag| flag.strip_prefix("-Cprofile-use="))
        .unwrap_or("");
    println!("cargo:rustc-env=DIGI_PGO_BUILD={profile}");
}

/// Embed only the stock and section fingerprints needed to identify local symbol sources.
fn symbol_port_fingerprints() {
    use std::{fmt::Write, path::PathBuf};

    let ports = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../ports");
    println!("cargo:rerun-if-changed={}", ports.display());
    let mut paths: Vec<_> = std::fs::read_dir(&ports)
        .expect("open ports directory")
        .map(|entry| entry.expect("read ports directory").path())
        .map(|dir| dir.join("port.toml")) // `[port]` is in the head file of a port folder
        .filter(|p| p.is_file())
        .collect();
    paths.sort();
    let mut source = String::from("const PORTS: &[PortFingerprint] = &[\n");
    for path in paths {
        println!("cargo:rerun-if-changed={}", path.display());
        let text = std::fs::read_to_string(&path).expect("read port file");
        let doc: toml::Table = text.parse().expect("parse port file");
        let port = &doc["port"];
        let field = |key: &str| port[key].as_str().expect("port field is text");
        let (device, firmware, stock, main) = (
            field("device"),
            field("version"),
            field("syx_sha256"),
            field("main_sha256"),
        );
        let dsp = port.get("dsp_sha256").and_then(toml::Value::as_str);
        writeln!(
            source,
            "    PortFingerprint {{ id: {id:?}, device: {device:?}, firmware: {firmware:?}, stock: {stock:?}, main: {main:?}, dsp: {dsp:?} }},",
            id = format!("{device}-{firmware}"),
        )
        .unwrap();
    }
    source.push_str("];\n");
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    std::fs::write(out.join("symbol_ports.rs"), source).expect("write port fingerprints");
}

/// The crates of this repository, from `Cargo.lock` (a package without a registry or git source), as `DIGI_OWN_CRATES`: the log sink sends
/// their records to the Log (`log_sink::source_of`).
fn own_crates() {
    let lock = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../Cargo.lock");
    println!("cargo:rerun-if-changed={}", lock.display());
    let text = std::fs::read_to_string(&lock).expect("read Cargo.lock");
    let doc: toml::Table = text.parse().expect("parse Cargo.lock");
    let names: Vec<String> = doc["package"]
        .as_array()
        .expect("Cargo.lock packages")
        .iter()
        .filter(|p| p.get("source").is_none())
        .map(|p| p["name"].as_str().expect("package name").replace('-', "_"))
        .collect();
    println!("cargo:rustc-env=DIGI_OWN_CRATES={}", names.join(","));
}
