//! `dk-stories`: renders every story of sdk/stories per device on the host reference canvas and compares it with its golden.
//! Run through `mise run stories:check` and `stories:update` (packages/dkstories/README.md), which supplies the glyph set and the font metrics.
mod c_glyph;
mod canvas_c;
mod focus_host;
mod font;
mod glyph_set;
mod image;
mod menu_story;
mod render;
mod screen;
mod script;
mod story;
mod story_clock;
mod story_device;
mod surface;
mod viewport_host;

use image::{Diff, Image};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

struct Args {
    update: bool,
    glyphs: PathBuf,
    metrics: PathBuf,
    golden: PathBuf,
    out: PathBuf,
    devices: Vec<(String, usize, usize)>,
    only: Option<String>,
}

fn parse() -> Result<Args, String> {
    let mut it = std::env::args().skip(1);
    let update = match it.next().as_deref() {
        Some("run") => false,
        Some("update") => true,
        _ => return Err("usage: dk-stories run|update --glyphs FILE --font FILE --golden DIR --out DIR --device ID:WxH... [--story NAME]".into()),
    };
    let mut a = Args {
        update,
        glyphs: PathBuf::new(),
        metrics: PathBuf::new(),
        golden: PathBuf::new(),
        out: PathBuf::new(),
        devices: vec![],
        only: None,
    };
    while let Some(flag) = it.next() {
        let value = it.next().ok_or(format!("{flag} needs a value"))?;
        match flag.as_str() {
            "--glyphs" => a.glyphs = value.into(),
            "--font" => a.metrics = value.into(),
            "--golden" => a.golden = value.into(),
            "--out" => a.out = value.into(),
            "--story" => a.only = Some(value),
            "--device" => {
                let (id, size) = value.split_once(':').ok_or("--device ID:WxH")?;
                let (w, h) = size.split_once('x').ok_or("--device ID:WxH")?;
                a.devices.push((
                    id.to_string(),
                    w.parse().map_err(|_| "width")?,
                    h.parse().map_err(|_| "height")?,
                ));
            }
            _ => return Err(format!("unknown option {flag}")),
        }
    }
    Ok(a)
}

fn read(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// The names of the goldens in `dir` that no story has.
fn orphans(dir: &Path, stories: &[story::Story]) -> Result<Vec<String>, String> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Ok(vec![]);
    };
    let mut names = vec![];
    for entry in entries {
        let name = entry
            .map_err(|e| e.to_string())?
            .file_name()
            .to_string_lossy()
            .into_owned();
        let gone = if let Some(story) = name.strip_suffix(".png") {
            (!stories.iter().any(|s| s.name == story)).then_some(story)
        } else {
            name.strip_suffix(".boxes.json")
                .filter(|story| !stories.iter().any(|s| s.name == *story && s.boxes))
        };
        if let Some(story) = gone {
            names.push(story.to_string());
        }
    }
    names.sort();
    Ok(names)
}

fn main() -> ExitCode {
    match go() {
        Ok(ok) => ExitCode::from(if ok { 0 } else { 1 }),
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::from(2)
        }
    }
}

fn go() -> Result<bool, String> {
    let a = parse()?;
    let set = glyph_set::GlyphSet::parse(&read(&a.glyphs)?)?;
    let fonts = font::Fonts::new(&set, &read(&a.metrics)?)?;
    story::set_glyphs(c_glyph::CGlyphs::all(&set));
    let (width, height) = a.devices.first().map_or((0, 0), |d| (d.1, d.2));
    if a.devices.iter().any(|d| (d.1, d.2) != (width, height)) {
        return Err("the Contexts gallery lays out one screen size: the devices differ".into());
    }
    let stories = story::stories(width as u32, height as u32);
    if let Some(only) = &a.only {
        if !stories.iter().any(|s| s.name == *only) {
            return Err(format!("no story is named {only}"));
        }
    }
    let mut all_ok = true;
    // every status word of the MODULES list has its picture
    for status in dkrt_menu_list::Status::ALL {
        let name = menu_story::story_of(status);
        if !stories.iter().any(|s| s.name == name) {
            println!("{name} missing: no story of the status {}", status.word());
            all_ok = false;
        }
    }
    let mut devices = vec![];
    for (device, width, height) in &a.devices {
        story_device::set(device)?;
        let mut entries = vec![];
        for s in stories
            .iter()
            .filter(|s| a.only.as_ref().is_none_or(|o| *o == s.name))
        {
            let (actual, cut) = render::render(s.draw, s.screen, &fonts, *width, *height)?;
            let clipped = cut.clipped();
            let file = format!("{}.png", s.name);
            let golden_path = a.golden.join(device).join(&file);
            let actual_path = a.out.join(device).join(format!("{}.actual.png", s.name));
            let diff_path = a.out.join(device).join(format!("{}.diff.png", s.name));
            actual.write(&actual_path)?;
            // the boxes a device test compares the screen with: written and checked with the golden
            let taken = story::take_boxes();
            let boxes_path = golden_path.with_extension("boxes.json");
            let boxes = if s.boxes {
                if !s.screen {
                    return Err(format!("{}: only a screen story keeps its boxes", s.name));
                }
                Some(format!("{}\n", json!(taken)))
            } else {
                None
            };
            let _ = std::fs::remove_file(&diff_path);
            if a.update {
                actual.write(&golden_path)?;
                if let Some(boxes) = &boxes {
                    std::fs::write(&boxes_path, boxes).map_err(|e| e.to_string())?;
                }
            }
            let status = match Image::read(&golden_path) {
                Err(_) if golden_path.exists() => "unreadable",
                Err(_) => "missing",
                Ok(golden) => match actual.diff(&golden) {
                    Diff::Same => "pass",
                    Diff::Size => "size",
                    Diff::Pixels(diff) => {
                        diff.write(&diff_path)?;
                        "fail"
                    }
                },
            };
            // a showcase draws nothing outside its canvas; an edge case may clip on purpose, and one that cuts a text declares it (a declaration with no cut is out of date)
            let differs = status == "fail";
            let stale_boxes = std::fs::read_to_string(&boxes_path).ok() != boxes;
            let status = if status == "pass" && stale_boxes {
                "boxes"
            } else {
                status
            };
            let status = if s.is_showcase() && clipped > 0 {
                "clipped"
            } else if cut.text() > 0 && !s.cuts_text {
                "cuts-text"
            } else if s.cuts_text && cut.text() == 0 {
                "no-cut"
            } else {
                status
            };
            if status != "pass" {
                all_ok = false;
            }
            println!("{device} {} {status}", s.name);
            entries.push(json!({ "name": s.name, "status": status, "contract": s.contract, "desc": s.desc, "showcase": s.is_showcase(), "screen": s.screen, "clipped": clipped, "textCut": cut.text(), "golden": golden_path.exists(), "diff": differs }));
        }
        // a golden whose story is gone (removed or renamed) is a failure too; only a full run knows them all
        if a.only.is_none() {
            for orphan in orphans(&a.golden.join(device), &stories)? {
                println!("{device} {orphan} orphan");
                all_ok = false;
            }
        }
        devices.push(json!({ "id": device, "width": width, "height": height, "stories": entries }));
    }
    // a story that includes a screen file proves nothing until it draws it; only a full run draws every story
    if a.only.is_none() {
        for screen in story::undrawn_screens() {
            println!("{screen} not-drawn: no story calls its draw (sdk/stories/scenarios)");
            all_ok = false;
        }
    }
    let manifest: Value = json!({ "devices": devices });
    std::fs::create_dir_all(&a.out).map_err(|e| e.to_string())?;
    std::fs::write(a.out.join("manifest.json"), manifest.to_string()).map_err(|e| e.to_string())?;
    Ok(all_ok)
}
