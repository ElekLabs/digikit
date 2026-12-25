// Compiles the story sources of sdk/stories (C, against sdk/include) into the runner.
use std::path::Path;

/// Every `.c` under `dir` (the stories sit in `sdk/stories/<tier>/<component>.c`); the goldens hold no source.
fn collect(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    for e in std::fs::read_dir(dir)
        .expect("sdk/stories")
        .filter_map(|e| e.ok())
    {
        let p = e.path();
        if p.is_dir() {
            println!("cargo:rerun-if-changed={}", p.display());
            collect(&p, out);
        } else if p.extension().is_some_and(|x| x == "c") {
            out.push(p);
        }
    }
}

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
    let mut sources = Vec::new();
    collect(&dir, &mut sources);
    // the component drawings the system package links (runtime/apps/ui-components/src): the same C the device draws with, so the goldens are the device's
    let components = root.join("../runtime/apps/ui-components/src");
    println!("cargo:rerun-if-changed={}", components.display());
    collect(&components, &mut sources);
    // the focus connectors of the package (the draws that read the module's focus, and the chooser view) sit beside the drawing sources
    let focus = root.join("../runtime/apps/ui-components/focus");
    println!("cargo:rerun-if-changed={}", focus.display());
    collect(&focus, &mut sources);
    // the stories of the package's own components (no module calls them: their sources sit beside them)
    let own = root.join("../runtime/apps/ui-components/stories");
    println!("cargo:rerun-if-changed={}", own.display());
    collect(&own, &mut sources);
    sources.sort();
    // one translation unit: a box finds the count of its parent by the address of the box functions, which every unit would otherwise have a copy of
    build.include(&components);
    build.include(&focus);
    let unity: String = sources
        .iter()
        .map(|s| format!("#include \"{}\"\n", s.display()))
        .collect();
    let unity_path = Path::new(&std::env::var("OUT_DIR").expect("OUT_DIR")).join("stories.c");
    std::fs::write(&unity_path, unity).expect("write stories.c");
    build.file(&unity_path);
    for s in &sources {
        println!("cargo:rerun-if-changed={}", s.display());
    }
    // sources outside sdk/stories that the stories include (the screens of the DIGIKIT menu, drawn by the view and by the stories)
    for f in [
        "browser_screen.c",
        "browser_screen.h",
        "info_screen.c",
        "info_screen.h",
        "shortcuts_draw.c",
        "shortcuts_draw.h",
        "dksp_page.h",
    ] {
        println!(
            "cargo:rerun-if-changed={}",
            root.join("../runtime/apps/digikit-menu/src")
                .join(f)
                .display()
        );
    }
    println!("cargo:rerun-if-changed={}", dir.display());
    println!("cargo:rerun-if-changed={}", root.join("include").display());
    // the chooser screen is a module's own source (sdk/src/chooser/screen.c), built as a unit of its own: the chooser stories drive it through the view pool's callbacks
    let screen = root.join("src/chooser/screen.c");
    println!("cargo:rerun-if-changed={}", screen.display());
    println!(
        "cargo:rerun-if-changed={}",
        root.join("src/chooser/screen.h").display()
    );
    build.file(&screen);
    build.compile("dkstories_c");
}
