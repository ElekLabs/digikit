use std::path::Path;

use super::*;

#[test]
fn a_same_image_restart_keeps_its_runtime_report() {
    let built = json!({"patched": true, "set": "emulator", "image_id": "ab", "has_runtime": true});
    let prepatched = json!({"patched": false, "reason": "the input has a patch record"});
    let skipped = json!({"patched": false, "skipped": "device has no digikit runtime"});
    // first load: the report of the load itself, or none for an image without a record
    assert_eq!(
        load_runtime_report(Some(built.clone()), None),
        Some(built.clone())
    );
    assert_eq!(
        load_runtime_report(Some(prepatched.clone()), None),
        Some(prepatched.clone())
    );
    assert_eq!(load_runtime_report(None, None), None);
    // restart of the installed image with `runtime: true`: the kept report stays
    assert_eq!(
        load_runtime_report(Some(prepatched.clone()), Some(built.clone())),
        Some(built.clone())
    );
    assert_eq!(
        load_runtime_report(None, Some(built.clone())),
        Some(built.clone())
    );
    // a report this load built wins over a kept one (another image has no kept report, so this is a fresh patch of the same bytes)
    let rebuilt = json!({"patched": true, "set": "emulator", "image_id": "cd"});
    assert_eq!(
        load_runtime_report(Some(rebuilt.clone()), Some(built)),
        Some(rebuilt)
    );
    // a load that is not a restart passes no kept report: nothing stale carries over
    assert_eq!(
        load_runtime_report(Some(skipped.clone()), None),
        Some(skipped)
    );
}

#[test]
fn a_patch_record_without_a_build_report_does_not_name_a_recipe() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    // the first stock image in firmware/ that the `device` recipe patches (any device shows the record)
    let mut files: Vec<PathBuf> = std::fs::read_dir(root.join("firmware"))
        .map(|d| d.flatten().map(|e| e.path()).collect())
        .unwrap_or_default();
    files.sort();
    let patched = files.iter().find_map(|path| {
        let stock = std::fs::read(path)
            .ok()
            .filter(|_| path.extension().is_some_and(|e| e == "syx"))?;
        let flash = patchkit_apply::flash::prepare_in_repo(&root, &stock, false, "device").ok()?;
        flash.ok().then_some((stock, flash))
    });
    let Some((stock, flash)) = patched else {
        eprintln!("SKIP: no stock firmware in firmware/ takes the device recipe");
        return;
    };
    assert_eq!(flash.summary_json()["recipe"], "device");

    let bypassed = json!({"runtime": {"patched": false, "set": "emulator"}});
    let patched = installed_runtime_info(&flash.image, &bypassed).unwrap();
    assert_eq!(patched["patched"], false);
    assert_eq!(patched["has_runtime"], true);
    assert!(patched.get("set").is_none());
    assert!(installed_runtime_info(&stock, &bypassed).is_none());
}
