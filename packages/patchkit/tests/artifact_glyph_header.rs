//! The generated glyph data against the glyphs it came from: packages/dkglyph renders the default set (through node), patchkit writes
//! `dk_glyphs.h` and `dk_glyphs.c`, and a host C program reads `widget/knob` frame 0 back through the `dk_glyph` record. Every pixel it
//! reads (column word, bit 31 is row 0) must be the pixel of the JSON (row-major hex), so the packing and the C record are proved together.

use patchkit::build::BuildOptions;
use patchkit::build::glyphs::{generate, read_json};
use patchkit::build::toolchain::Env;
use serde_json::Value;
use std::path::PathBuf;
use std::process::Command;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

const MAIN: &str = r#"
#include <stdio.h>
#include <dk_glyphs.h>
int main(void) {
    const dk_glyph *g = &dk_glyph_widget_knob;
    printf("%u %u %u %u\n", (unsigned)g->w, (unsigned)g->h, (unsigned)g->kind, (unsigned)g->frame_count);
    for (unsigned y = 0; y < g->h; y++) {
        for (unsigned x = 0; x < g->w; x++) putchar(((g->frames[x] >> (31 - y)) & 1) ? '#' : '.');
        putchar('\n');
    }
    return 0;
}
"#;

#[test]
fn a_knob_frame_reads_back_pixel_for_pixel_through_the_c_record() {
    let empty_module = tempfile::tempdir().unwrap();
    let json = read_json(&root(), empty_module.path()).unwrap();
    let generated = generate(&json).unwrap();
    let dir = tempfile::tempdir().unwrap();
    for (name, text) in &generated.files {
        std::fs::write(dir.path().join(name), text).unwrap();
    }
    std::fs::write(dir.path().join("main.c"), MAIN).unwrap();
    let exe = dir.path().join("main");
    let build = Command::new("cc")
        .args(["-std=c11", "-Wall", "-Wextra", "-Werror", "-I"])
        .arg(dir.path())
        .arg("-I")
        .arg(root().join("sdk/include"))
        .arg("-o")
        .arg(&exe)
        .arg(dir.path().join("main.c"))
        .arg(dir.path().join("dk_glyphs.c"))
        .output()
        .expect("this test needs a host C compiler named cc on PATH");
    assert!(
        build.status.success(),
        "{}",
        String::from_utf8_lossy(&build.stderr)
    );
    let run = Command::new(&exe).output().unwrap();
    assert!(run.status.success());
    let text = String::from_utf8(run.stdout).unwrap();
    let mut lines = text.lines();

    let set: Value = serde_json::from_str(&json).unwrap();
    let knob = set["glyphs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|g| g["id"] == "widget/knob")
        .expect("the default set has widget/knob");
    let (w, h) = (
        knob["w"].as_u64().unwrap() as usize,
        knob["h"].as_u64().unwrap() as usize,
    );
    assert_eq!(knob["kind"], "value");
    assert_eq!(
        lines.next().unwrap(),
        format!("{w} {h} 1 {}", knob["frames"].as_array().unwrap().len())
    );
    let bytes: Vec<u8> = (0..knob["frames"][0].as_str().unwrap().len() / 2)
        .map(|i| {
            u8::from_str_radix(&knob["frames"][0].as_str().unwrap()[2 * i..2 * i + 2], 16).unwrap()
        })
        .collect();
    for y in 0..h {
        let want: String = (0..w)
            .map(|x| {
                let i = y * w + x;
                if bytes[i / 8] & (0x80 >> (i % 8)) != 0 {
                    '#'
                } else {
                    '.'
                }
            })
            .collect();
        assert_eq!(lines.next().unwrap(), want, "row {y}");
    }
    assert!(bytes.iter().any(|&b| b != 0), "frame 0 has lit pixels");
}

/// The big-endian hex of the frame words of `dk_glyph_<id>` in the generated source, as the packed rodata holds them.
fn frame_bytes(source: &str, c_name: &str) -> String {
    let start = source
        .find(&format!("{c_name}_frames[] = {{"))
        .expect("the glyph has a frame array");
    let body = &source[start..source[start..].find("};").unwrap() + start];
    body.match_indices("0x")
        .map(|(i, _)| &body[i + 2..i + 10])
        .collect()
}

#[test]
fn a_glyph_named_only_by_a_later_object_is_linked_and_an_unused_one_is_not() {
    let env = Env::new(&root());
    if !env.m68k_or_skip() {
        return;
    }
    let fixture = root().join("packages/patchkit/tests/fixtures/modules/glyph-two-objects");
    let out = tempfile::tempdir().unwrap();
    patchkit::build::build_module(
        &fixture,
        &BuildOptions {
            root: root(),
            out: Some(out.path().to_path_buf()),
            ..Default::default()
        },
    )
    .unwrap();

    let json = read_json(&root(), &fixture).unwrap();
    let source = generate(&json)
        .unwrap()
        .files
        .into_iter()
        .find(|(name, _)| name == "dk_glyphs.c")
        .unwrap()
        .1;
    let packed = |obj: &str| -> String {
        let dko: Value =
            serde_json::from_str(&std::fs::read_to_string(out.path().join(obj)).unwrap()).unwrap();
        dko["sections"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s["hex"].as_str().unwrap_or(""))
            .collect()
    };
    // the glyph source rides on the first object, which names no glyph
    let first = packed("build/first.dko.json");
    let knob = frame_bytes(&source, "dk_glyph_widget_knob");
    assert!(first.contains(&knob), "the knob frames are linked in");
    let set: Value = serde_json::from_str(&json).unwrap();
    let other = set["glyphs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| g["id"].as_str().unwrap().replace(['/', '-'], "_"))
        .map(|id| frame_bytes(&source, &format!("dk_glyph_{id}")))
        .find(|b| !knob.contains(b.as_str()) && !b.is_empty())
        .expect("another glyph that differs from the knob");
    assert!(!first.contains(&other), "a glyph no source names is pruned");
}

/// A module that draws `tone/sub-fold`, whose pixel words read as a protected window start, packs: the pack guard leaves the generated frames
/// out of its scan (`protect`). The same guard still refuses a real window address in ordinary data (the unit tests of `protect`).
#[test]
fn a_module_that_draws_tone_sub_fold_packs() {
    use patchkit::module::{LibrarySource, selected_library};
    use patchkit::pack::{PackOptions, pack_module};
    let env = Env::new(&root());
    if !env.m68k_or_skip() {
        return;
    }
    let ids = ["test/glyph-set".to_string()];
    let lib = selected_library(&root(), &LibrarySource::default(), false, &ids, &ids).unwrap();
    pack_module(
        &lib,
        &ids[0],
        &PackOptions {
            device: Some(patchkit::devdata::all()[0].short.clone()),
            ..Default::default()
        },
    )
    .unwrap();
}
