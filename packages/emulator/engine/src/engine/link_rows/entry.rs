//! The stored form of a [`DspLinkImage`]: its file name and its JSON.

use elektron_native_boot::WindowBases;
use patchkit_apply::apply::WireExtension;
use serde_json::{Value, json};

use crate::runtime_patch::DspLinkImage;

#[cfg(test)]
mod tests;

/// The name's `SRC_ID` covers the code that makes the plan. This number covers the rest: bump it when what
/// `runtime_patch::dsp_window_rows` reads from the plan, or the layout of the entry, changes.
const FORMAT: u32 = 1;

pub(super) fn name(image_sha256: &str) -> String {
    format!("link-rows-{}-{image_sha256}.json", patchkit_src_id::SRC_ID)
}

pub(super) fn encode(image: &DspLinkImage) -> Vec<u8> {
    let wire_extensions: Vec<Value> = image
        .wire_extensions
        .iter()
        .map(|e| json!({"site": e.site, "wire_bytes": e.wire_bytes}))
        .collect();
    json!({
        "format": FORMAT,
        "window_rows": image.window_rows,
        "wire_extensions": wire_extensions,
        "bases": {"slots": image.bases.slots, "area": image.bases.area, "rows": image.bases.rows},
    })
    .to_string()
    .into_bytes()
}

/// `None` for anything but a whole entry of this format.
pub(super) fn decode(data: &[u8]) -> Option<DspLinkImage> {
    let entry: Value = serde_json::from_slice(data).ok()?;
    if number(&entry["format"])? != FORMAT {
        return None;
    }
    let wire_extensions = entry["wire_extensions"]
        .as_array()?
        .iter()
        .map(|e| {
            let wire_bytes = match e.get("wire_bytes")? {
                Value::Null => None,
                n => Some(number(n)?),
            };
            Some(WireExtension {
                site: e["site"].as_str()?.to_string(),
                wire_bytes,
            })
        })
        .collect::<Option<Vec<_>>>()?;
    let bases = &entry["bases"];
    Some(DspLinkImage {
        window_rows: pair(&entry["window_rows"])?,
        wire_extensions,
        bases: WindowBases {
            slots: number(&bases["slots"])?,
            area: number(&bases["area"])?,
            rows: pair(&bases["rows"])?,
        },
    })
}

fn number(value: &Value) -> Option<u32> {
    u32::try_from(value.as_u64()?).ok()
}

fn pair(value: &Value) -> Option<[u32; 2]> {
    match value.as_array()?.as_slice() {
        [a, b] => Some([number(a)?, number(b)?]),
        _ => None,
    }
}
