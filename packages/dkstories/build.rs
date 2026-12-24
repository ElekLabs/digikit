// Compiles the story sources of sdk/stories (C, against sdk/include) into the runner, and writes the story index from the same files: nothing is registered by hand.
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// Every `.c` under `dir` (the stories sit in `sdk/stories/<tier>/<component>.c`); the goldens hold no source.
fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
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

/// The components (header or package source base names) that need no story file of their own, each with where it is drawn or why it needs none.
const NO_STORY: &[(&str, &str)] = &[
    (
        "ui_components",
        "the package's shared declarations, no component",
    ),
    (
        "focus_internal",
        "the package's shared declarations, no component",
    ),
    ("frame_window", "frame and column arithmetic, draws nothing"),
    ("path", "path texts, draws nothing"),
    ("row_sort", "the chooser's row rules, draws nothing"),
    ("sample_text", "the chooser's texts, draws nothing"),
    (
        "sample_view",
        "no story yet: the PLAY mark, whose draw calls sdk/tests/page/widgets.c checks",
    ),
    ("sub_canvas", "the boxes every story draws in"),
    ("text", "text helpers, draws nothing"),
    (
        "chooser_view",
        "drawn by the chooser stories (sdk/stories/scenarios/chooser.c)",
    ),
    (
        "focus_panel",
        "drawn by chooser_view, in the chooser stories",
    ),
    (
        "focus_list",
        "drawn by sdk/stories/components/browser_list.c",
    ),
    (
        "focus_scroll_page",
        "drawn by the package's stories/scroll_page.c",
    ),
];

/// The `.c` files at the root of sdk/stories that are no story file: the runner's own code. A story file sits in `stories/<tier>/`.
const ROOT_HELPERS: &[&str] = &["gather", "run", "waveform_fixture"];

/// The list function of a story file under `dir`: `<tier>/<name>.c` exports `dk_stories_<tier>_<name>` (a list function per file; a file without it does not link). None for a file that is no
/// story file of its own: the helpers at the root, the host gallery and the contract files (their tier's `contracts.c` gathers them).
fn list_function(dir: &Path, source: &Path) -> Option<String> {
    let rel = source
        .strip_prefix(dir)
        .ok()?
        .to_str()?
        .strip_suffix(".c")?;
    let Some((tier, name)) = rel.split_once('/') else {
        assert!(
            ROOT_HELPERS.contains(&rel),
            "{}: a story file sits in sdk/stories/<tier>/ (a helper of the runner is named in ROOT_HELPERS)",
            source.display()
        );
        return None;
    };
    (tier != "host" && !name.ends_with(".contract")).then(|| format!("dk_stories_{tier}_{name}"))
}

/// The C of `dk_story_list` (story.h) over the list functions `lists`: the contract stories first, then by tier and name. A list with no story stops the runner with its name: a file that
/// lists none is no story of its component.
fn index(mut lists: Vec<String>) -> String {
    lists.sort_by_key(|f| (!f.ends_with("_contracts"), f.clone()));
    let mut out = String::from("#include <stdio.h>\n#include <stdlib.h>\n");
    for f in &lists {
        out += &format!("const dk_story *{f}(unsigned *count);\n");
    }
    out += "const dk_story *dk_story_list(unsigned *count)\n{\n    enum { DK_STORY_MAX = 512 };\n    static dk_story all[DK_STORY_MAX];\n    static unsigned n;\n    static const dk_stories_list lists[] = {\n";
    for f in &lists {
        out += &format!("        {f},\n");
    }
    out += "    };\n    static const char *const names[] = {\n";
    for f in &lists {
        out += &format!("        \"{f}\",\n");
    }
    out += "    };\n    for (unsigned i = 0; !n && i < sizeof lists / sizeof lists[0]; i++) {\n        unsigned k = 0;\n        lists[i](&k);\n        if (!k) {\n            fprintf(stderr, \"dk-stories: %s lists no story\\n\", names[i]);\n            exit(1);\n        }\n    }\n";
    out += "    if (!n)\n        n = dk_stories_gather(lists, sizeof lists / sizeof lists[0], all, DK_STORY_MAX);\n    *count = n;\n    return all;\n}\n";
    out
}

/// Every component has a story file, or stands in `NO_STORY`: the SDK's widgets and components (`sdk/include/dk/ui/<tier>/<name>.h`, the story `stories/<tier>/<name>.c`) and the package's own
/// sources (`ui-components/{src,focus}/<name>.c` or `.h`, the story `ui-components/stories/<name>.c` or the SDK's of that name).
fn check_components(sdk: &Path, package: &Path) {
    let tiers = ["widgets", "components"];
    let sdk_stories: Vec<_> = tiers.iter().map(|t| sdk.join("stories").join(t)).collect();
    let mut wanted = Vec::new();
    for (tier, stories) in tiers.iter().zip(&sdk_stories) {
        wanted.push((
            sdk.join("include/dk/ui").join(tier),
            &["h"][..],
            vec![stories.clone()],
        ));
    }
    let mut own = vec![package.join("stories")];
    own.extend(sdk_stories.iter().cloned());
    for sub in ["src", "focus"] {
        wanted.push((package.join(sub), &["c", "h"][..], own.clone()));
    }
    let mut missing = Vec::new();
    for (sources, extensions, stories) in wanted {
        println!("cargo:rerun-if-changed={}", sources.display());
        for dir in &stories {
            println!("cargo:rerun-if-changed={}", dir.display());
        }
        for e in std::fs::read_dir(&sources)
            .expect("component sources")
            .filter_map(|e| e.ok())
        {
            let source = e.path();
            let Some(name) = source.file_stem().and_then(|n| n.to_str()) else {
                continue;
            };
            if source
                .extension()
                .is_some_and(|x| extensions.iter().any(|w| x == *w))
                && !NO_STORY.iter().any(|(n, _)| *n == name)
                && !stories
                    .iter()
                    .any(|d| d.join(format!("{name}.c")).is_file())
            {
                missing.push(format!(
                    "{}: no story file {}",
                    source.display(),
                    stories[0].join(format!("{name}.c")).display()
                ));
            }
        }
    }
    missing.sort();
    assert!(
        missing.is_empty(),
        "a component without a story (add one, or name it in NO_STORY with the reason):\n{}",
        missing.join("\n")
    );
}

/// Every screen file is drawn by a story. A `*_screen.c` of the menu or of a module (`modules/<kind>/<author>/<name>/src/c`) runs no device test (`hostProven` of
/// tools/nx/runtime-areas.json), so its story's goldens are what proves it: `compiled`, the files the story build reads, must hold each one.
fn check_screens(repo: &Path, compiled: &[PathBuf]) {
    let modules = repo.join("modules");
    println!("cargo:rerun-if-changed={}", modules.display());
    let mut dirs = vec![repo.join("runtime/apps/digikit-menu/src")];
    let children = |dir: &Path| -> Vec<PathBuf> {
        std::fs::read_dir(dir)
            .map(|d| d.filter_map(|e| e.ok()).map(|e| e.path()).collect())
            .unwrap_or_default()
    };
    for kind in children(&modules) {
        for author in children(&kind) {
            dirs.extend(children(&author).into_iter().map(|m| m.join("src/c")));
        }
    }
    let compiled: HashSet<PathBuf> = compiled
        .iter()
        .filter_map(|p| p.canonicalize().ok())
        .collect();
    let mut missing: Vec<String> = dirs
        .iter()
        .flat_map(|d| children(d))
        .filter(|f| f.to_str().is_some_and(|n| n.ends_with("_screen.c")))
        .filter(|f| !f.canonicalize().is_ok_and(|f| compiled.contains(&f)))
        .map(|f| f.strip_prefix(repo).unwrap_or(&f).display().to_string())
        .collect();
    missing.sort();
    assert!(
        missing.is_empty(),
        "a screen file that no story draws (include it in a story of sdk/stories/scenarios and draw each of its states):\n{}",
        missing.join("\n")
    );
}

/// Has cargo rebuild when a file that goes into `units` changes: the compiler's own dependency list of them, so no include is listed by hand. A generated unit of `OUT_DIR` is left out: it
/// is written by this script.
/// Returns those files.
fn watch_includes(build: &cc::Build, units: &[&Path]) -> Vec<PathBuf> {
    let out_dir = std::env::var("OUT_DIR").expect("OUT_DIR");
    let deps = build
        .get_compiler()
        .to_command()
        .arg("-MM")
        .args(units)
        .output()
        .expect("the C compiler's dependency list");
    assert!(
        deps.status.success(),
        "cc -MM: {}",
        String::from_utf8_lossy(&deps.stderr)
    );
    // make rules: `target: file file \` over lines
    let mut read = Vec::new();
    for word in String::from_utf8_lossy(&deps.stdout).split_whitespace() {
        if word != "\\" && !word.ends_with(':') && !word.starts_with(&out_dir) {
            println!("cargo:rerun-if-changed={word}");
            read.push(PathBuf::from(word));
        }
    }
    read
}

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../sdk");
    let dir = root.join("stories");
    let mut build = cc::Build::new();
    build
        .include(root.join("include"))
        .include(root.join("../runtime/core/include"))
        .include(&dir)
        // the components say what they cut out of a text, and the runner counts it (<dk/ui/layout/text_fit.h>)
        .define("DK_TEXT_CUT_COUNTED", None)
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
    check_components(&root, &root.join("../runtime/apps/ui-components"));
    let lists = sources
        .iter()
        .filter_map(|s| match s.strip_prefix(&own) {
            // the package's stories are of its components
            Ok(name) => Some(format!(
                "dk_stories_components_{}",
                name.with_extension("").display()
            )),
            Err(_) => list_function(&dir, s),
        })
        .collect();
    // one translation unit: a box finds the count of its parent by the address of the box functions, which every unit would otherwise have a copy of
    build.include(&components);
    build.include(&focus);
    let mut unity: String = sources
        .iter()
        .map(|s| format!("#include \"{}\"\n", s.display()))
        .collect();
    unity += &index(lists);
    let unity_path = Path::new(&std::env::var("OUT_DIR").expect("OUT_DIR")).join("stories.c");
    std::fs::write(&unity_path, unity).expect("write stories.c");
    build.file(&unity_path);
    println!("cargo:rerun-if-changed={}", dir.display());
    println!("cargo:rerun-if-changed={}", root.join("include").display());
    // the chooser screen is a module's own source (sdk/src/chooser/screen.c), built as a unit of its own: the chooser stories drive it through the view pool's callbacks
    let screen = root.join("src/chooser/screen.c");
    build.file(&screen);
    let compiled = watch_includes(&build, &[&unity_path, &screen]);
    check_screens(&root.join(".."), &compiled);
    build.compile("dkstories_c");
}
