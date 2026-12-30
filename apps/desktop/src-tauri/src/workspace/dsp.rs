//! The DSP section of the document. `report_folder` names a report that an older app saved (`dsp/<digest>`). No code reads the report
//! now, but Save keeps the folder and its name.
use dsp_fixture::valid_module_id;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Dsp {
    pub(super) module: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) report_folder: Option<String>,
}

impl Dsp {
    pub(super) fn valid(&self) -> bool {
        valid_module_id(&self.module)
            && self
                .report_folder
                .as_ref()
                .is_none_or(|folder| folder.strip_prefix("dsp/").is_some_and(hex_digest))
    }
}

pub(super) fn hex_digest(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f'))
}

#[cfg(test)]
mod tests;
