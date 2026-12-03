use super::*;
use crate::workspace::{
    blob::{Blob, Disk},
    bundle::tests::{document, edited, fixture},
    location::Location,
    persist::persist,
    source::Source,
};
use serde_json::json;

#[test]
fn a_report_is_copied_into_the_working_folder_and_survives_a_save_and_a_move_and_failed_copies_change_nothing()
 {
    let saved = fixture();
    let working = tempfile::tempdir().unwrap();
    let (saved_at, working_at) = (Location::new(saved.path()), Location::new(working.path()));
    let source = tempfile::tempdir().unwrap();
    fs::create_dir(source.path().join("quality-media")).unwrap();
    let media = [
        ("comparison", "json", &b"{}"[..]),
        ("audio", "wav", &b"RIFF"[..]),
        ("plot", "png", &b"PNG"[..]),
    ]
    .map(|(name, ext, bytes)| {
        let relative = format!("quality-media/{name}-{}.{ext}", sha256_hex(bytes));
        fs::write(source.path().join(&relative), bytes).unwrap();
        (relative, bytes)
    });
    let unreferenced = format!("quality-media/audio-{}.wav", "0".repeat(64));
    fs::write(source.path().join(&unreferenced), b"unreferenced").unwrap();
    let report = json!({
        "schema": "dk.module-quality/1",
        "module": "some/fx",
        "scope": "declarative SHARC rig checks",
        "sampleRate": 48000,
        "outcome": "fail",
        "diagnostics": [],
        "files": [],
        "comparisons": [{
            "file": media[0].0,
            "baseline": { "file": "outside.wav", "wav": media[1].0 },
            "candidate": { "file": "../../outside.wav", "wav": "../../outside.wav" },
            "plots": [media[2].0]
        }]
    });
    let report_bytes = serde_json::to_vec_pretty(&report).unwrap();
    let report_file = source.path().join("quality.json");
    fs::write(&report_file, &report_bytes).unwrap();
    let report_source = || ReportSource {
        folder: source.path().to_owned(),
        sha256: sha256_hex(&report_bytes),
    };
    let report_folder = copy(working.path(), "some/fx", &report_source()).unwrap();
    assert_eq!(report_folder, format!("dsp/{}", sha256_hex(&report_bytes)));
    // the copy is in the working folder; the saved folder has nothing until a save
    assert!(!saved.path().join("dsp").exists());
    let with_report = edited(&document(), |v| {
        v["dsp"] = json!({"module": "some/fx", "reportFolder": report_folder});
    });
    persist(
        &Disk,
        &saved_at,
        &with_report,
        &[Source::Location(&working_at)],
        &[],
    )
    .unwrap();
    let digest = report_folder.strip_prefix("dsp/").unwrap().to_string();
    assert!(saved_at.holds(&Blob::Report(digest)));

    // refused copies leave the last save as it is
    let manifest = fs::read(saved.path().join("workspace.json")).unwrap();
    assert!(copy(working.path(), "another/fx", &report_source()).is_err());
    let mut replacement = report;
    replacement["outcome"] = json!("pass");
    fs::write(&report_file, serde_json::to_vec(&replacement).unwrap()).unwrap();
    let stale = copy(working.path(), "some/fx", &report_source())
        .err()
        .expect("stale report must be rejected");
    assert!(stale.contains("changed since it was opened"));
    fs::write(&report_file, &report_bytes).unwrap();
    fs::write(source.path().join(&media[1].0), b"changed").unwrap();
    assert!(copy(working.path(), "some/fx", &report_source()).is_err());
    #[cfg(unix)]
    {
        let path = source.path().join(&media[1].0);
        let external = tempfile::NamedTempFile::new().unwrap();
        fs::write(external.path(), media[1].1).unwrap();
        fs::remove_file(&path).unwrap();
        std::os::unix::fs::symlink(external.path(), path).unwrap();
        assert!(copy(working.path(), "some/fx", &report_source()).is_err());
    }
    assert_eq!(
        fs::read(saved.path().join("workspace.json")).unwrap(),
        manifest
    );
    drop(source);

    let dest = tempfile::tempdir().unwrap();
    let moved = dest.path().join("moved");
    fs::rename(saved.path(), &moved).unwrap();
    let reopened = Location::new(&moved).read_document().unwrap();
    assert_eq!(
        reopened.dsp().unwrap().report_folder.as_deref(),
        Some(report_folder.as_str())
    );
    let bundle = moved.join(report_folder);
    assert_eq!(fs::read(bundle.join("quality.json")).unwrap(), report_bytes);
    for (relative, bytes) in media {
        assert_eq!(fs::read(bundle.join(relative)).unwrap(), bytes);
    }
    assert!(!bundle.join(unreferenced).exists());
}
