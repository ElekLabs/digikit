// Compiles the story sources of sdk/stories (C, against sdk/include) into the runner.
use std::path::Path;

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../sdk");
    let dir = root.join("stories");
    let mut build = cc::Build::new();
    build
        .include(root.join("include"))
        .include(&dir)
        .warnings(true)
        .warnings_into_errors(true)
        .std("c11");
    let mut sources: Vec<_> = std::fs::read_dir(&dir)
        .expect("sdk/stories")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "c"))
        .collect();
    sources.sort();
    for s in &sources {
        build.file(s);
        println!("cargo:rerun-if-changed={}", s.display());
    }
    println!("cargo:rerun-if-changed={}", dir.display());
    println!("cargo:rerun-if-changed={}", root.join("include").display());
    build.compile("dkstories_c");
}
