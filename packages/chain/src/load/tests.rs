use super::*;
use std::path::Path;

/// The one check that the data and the model agree: every device file with a `[chain]` table loads and builds.
#[test]
fn every_device_table_builds() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../devices");
    let mut with_table = 0;
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "toml") {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        let name = path.display();
        if let Some(data) =
            ChainData::from_device_toml(&text).unwrap_or_else(|e| panic!("{name}: {e}"))
        {
            let chain = data.chain().unwrap_or_else(|e| panic!("{name}: {e}"));
            assert!(
                chain.slots().limit(Route::Send) <= chain.slots().total(),
                "{name}"
            );
            with_table += 1;
        }
    }
    assert_eq!(with_table, 3, "the three devices with a chain");
}

#[test]
fn a_file_without_a_table_has_no_chain() {
    assert!(
        ChainData::from_device_toml("[device]\nshort = \"x\"\n")
            .unwrap()
            .is_none()
    );
}

#[test]
fn an_unknown_word_is_refused() {
    let text = "[chain]\nframes = 32\n[chain.slots]\ntotal = 0\nsend = 0\n[[chain.bus]]\nid = \"a\"\nformat = \"q99\"\nlayout = \"lanes\"\nchannels = 1\n";
    assert!(matches!(
        ChainData::from_device_toml(text),
        Err(LoadError::Word {
            what: "bus format",
            ..
        })
    ));
}
