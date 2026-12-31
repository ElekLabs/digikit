use crate::workspace::{
    blob::{Blob, Disk},
    bundle::tests::{document, edited, fixture},
    location::Location,
    persist::persist,
    source::Source,
};
use serde_json::json;
use std::fs;

/// A folder that an older app saved with a DSP report: it opens, and Save and Save As keep the report.
#[test]
fn a_workspace_with_a_saved_report_still_opens_and_saves() {
    let saved = fixture();
    let digest = "a".repeat(64);
    let report = saved.path().join("dsp").join(&digest);
    fs::create_dir_all(report.join("quality-media")).unwrap();
    fs::write(report.join("quality.json"), "report").unwrap();
    fs::write(report.join("quality-media/audio.wav"), "audio").unwrap();
    let old = edited(&document(), |v| {
        v["dsp"] = json!({"module": "some/fx", "reportFolder": format!("dsp/{digest}")});
    });
    let saved_at = Location::new(saved.path());
    persist(&Disk, &saved_at, &old, &[], &[]).unwrap();

    let opened = saved_at.read_document().unwrap();
    assert_eq!(
        opened.dsp().unwrap().report_folder.as_deref(),
        Some(format!("dsp/{digest}").as_str())
    );
    persist(&Disk, &saved_at, &opened, &[], &[]).unwrap();
    let other = fixture();
    let other_at = Location::new(other.path());
    persist(
        &Disk,
        &other_at,
        &opened,
        &[Source::Location(&saved_at)],
        &[],
    )
    .unwrap();

    assert!(other_at.has(&Blob::Report(digest.clone())));
    for root in [saved.path(), other.path()] {
        let report = root.join("dsp").join(&digest);
        assert_eq!(fs::read(report.join("quality.json")).unwrap(), b"report");
        assert_eq!(
            fs::read(report.join("quality-media/audio.wav")).unwrap(),
            b"audio"
        );
    }
}
