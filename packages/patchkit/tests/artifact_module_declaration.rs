//! A module with a declaration table, built by the ColdFire compiler and packed: the header's layouts are the reader's, the tables are exports, and the ids are the committed ones.

use patchkit::dkm::Dkm;

/// The fixture `test/declared-tables` (skipped when the toolchain is not installed).
#[test]
fn a_compiled_parameter_table_is_checked_and_exported() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    if !patchkit::build::toolchain::Env::new(&root).m68k_or_skip() {
        return;
    }
    let out = std::env::temp_dir().join(format!("pk-declared-tables-{}.dkm", std::process::id()));
    let r = std::process::Command::new(env!("CARGO_BIN_EXE_patchkit"))
        .arg("--root")
        .arg(&root)
        .args(["pack", "test/declared-tables", "--device", "dt2", "-o"])
        .arg(&out)
        .output()
        .unwrap();
    assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    let file = std::fs::read(&out).unwrap();
    let _ = std::fs::remove_file(&out);
    let dkm = Dkm::parse(&file).unwrap();
    let header = dkheader::PackageHeader::parse(&dkm.register).unwrap();
    let (_, exports) = header.items(dkheader::tag::EXPORTS).unwrap();
    let named: Vec<u32> = exports
        .as_chunks::<8>()
        .0
        .iter()
        .map(|e| u32::from_be_bytes([e[0], e[1], e[2], e[3]]))
        .collect();
    for name in ["dk_module_parameters", "dk_module_parameters_count"] {
        assert!(named.contains(&dkheader::name_hash(name)), "{name}");
    }
}
