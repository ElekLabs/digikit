use std::fs;

use serde_json::json;

use super::Recorded;
use crate::plan::PlayCase;

struct Dir(std::path::PathBuf);

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_recording_is_judged_by_what_it_shows() {
    let dir = Dir(std::env::temp_dir().join(format!("dsp-recorded-{}", std::process::id())));
    fs::create_dir(&dir.0).unwrap();
    fs::write(dir.0.join("out.wav"), crate::mono_wav(&[0.25; 64])).unwrap();
    let manifest = |ends: serde_json::Value| {
        let mut manifest =
            json!({"module": "a/b", "device": "st", "case": "one", "wav": "out.wav"});
        if ends != "absent" {
            manifest["ends"] = ends;
        }
        fs::write(dir.0.join("capture.json"), manifest.to_string()).unwrap();
        Recorded::read(&dir.0).unwrap().unwrap()
    };
    let case: PlayCase = serde_json::from_value(json!({
        "name": "one",
        "play": {"kind": "note", "note": 60},
        "steps": [],
        "checks": [
            {"kind": "peak", "max": 0.3},
            {"kind": "peak", "max": 0.3, "channel": "right"},
            {"kind": "cursor", "index": 2, "equals": 1},
            {"kind": "voice-ends", "after": 0, "within": 1},
        ],
    }))
    .unwrap();
    let judged = manifest("absent".into())
        .judge(&dir.0, &case, &dir.0)
        .unwrap();
    assert_eq!(judged.passed, 1);
    assert_eq!(judged.unjudged, ["peak", "cursor", "voice-ends"]);
    assert!(judged.failures.is_empty());
    // a voice that told that it did not end fails the check of its end
    let judged = manifest(serde_json::Value::Null)
        .judge(&dir.0, &case, &dir.0)
        .unwrap();
    assert_eq!(judged.failures.len(), 1);
    assert_eq!(
        manifest(1.into())
            .judge(&dir.0, &case, &dir.0)
            .unwrap()
            .passed,
        2
    );
}
