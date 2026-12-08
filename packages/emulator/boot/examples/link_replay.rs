//! Replay a recorded DSP link session through the link responder and list every byte of its replies that differs from
//! the real DSP's (`DIGI_LINK_SHADOW=<dir>` records the `.dkls`; see `link_shadow`).
//!
//! `cargo run -p elektron-native-boot --example link_replay -- FILE.dkls...` prints one JSON report per file.

fn main() {
    let files: Vec<String> = std::env::args().skip(1).collect();
    if files.is_empty() {
        eprintln!("usage: link_replay FILE.dkls...");
        std::process::exit(2);
    }
    for file in files {
        match elektron_native_boot::link_shadow::replay(std::path::Path::new(&file)) {
            Ok(diffs) => println!("{file}: {}", diffs.report()),
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
    }
}
