//! The runtime report of an image: what a load requested, what the image holds and what a patch installed.

use super::*;

fn includes_runtime(modules: &[String]) -> bool {
    modules
        .iter()
        .any(|module| patchkit_apply::live::owner_id(module) == "core/runtime")
}

pub(in crate::engine) fn patch_runtime_info(image: &[u8]) -> Option<Value> {
    patchkit_apply::verify::patch_record(image)
        .ok()
        .flatten()
        .map(|record| {
            json!({
                "patched": false, "reason": "the image has a patch record",
                "has_runtime": includes_runtime(&record.modules),
                "modules": record.modules, "base_sha256": record.base_sha256,
            })
        })
}

pub(in crate::engine) fn installed_runtime_info(image: &[u8], report: &Value) -> Option<Value> {
    report
        .get("runtime")
        .filter(|r| r["patched"] == true && r["set"].is_string())
        .cloned()
        .or_else(|| patch_runtime_info(image))
}

/// The runtime report of a load. A report this load built (`patched: true`) is the answer. Otherwise the report kept for the same installed image (a restart) stays: an input that
/// already has a patch record reports `patched: false` without a set, which would replace the kept report with less.
pub fn load_runtime_report(requested: Option<Value>, kept: Option<Value>) -> Option<Value> {
    match requested {
        Some(r) if r["patched"] == true => Some(r),
        other => kept.or(other),
    }
}

#[cfg(test)]
mod tests;
