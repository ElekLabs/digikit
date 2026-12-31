//! A result set as a file: `json` is the data, `html` is the report page with the data and its sound inside.

use serde_json::Value;

use super::report::{ReportSet, SCHEMA};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Format {
    Json,
    Html,
}

impl Format {
    pub fn parse(value: &str) -> Result<Self, String> {
        match value.trim() {
            "json" => Ok(Self::Json),
            "html" => Ok(Self::Html),
            _ => Err("A result has the formats json and html.".into()),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Json => "json",
            Self::Html => "html",
        }
    }
}

/// The theme and palette a page starts with.
#[derive(Clone, Copy, Debug)]
pub struct Look<'a> {
    pub theme: &'a str,
    pub palette: &'a str,
}

impl Default for Look<'_> {
    fn default() -> Self {
        Self {
            theme: "digikit",
            palette: "lavender",
        }
    }
}

/// A result file as data; an error when it is no baseline result.
pub fn read_set(text: &[u8]) -> Result<ReportSet, String> {
    let value: Value =
        serde_json::from_slice(text).map_err(|e| format!("No baseline result: {e}"))?;
    if value["schema"] != SCHEMA {
        return Err(format!("No baseline result: the schema is not {SCHEMA}."));
    }
    serde_json::from_value(value).map_err(|e| format!("No baseline result: {e}"))
}

/// The set in `format`. `template` is the built report page, needed for `html` only.
pub fn emit(
    set: &ReportSet,
    format: Format,
    template: Option<&str>,
    look: Look,
) -> Result<String, String> {
    let data = serde_json::to_string(set).map_err(|e| e.to_string())?;
    match format {
        Format::Json => Ok(data),
        Format::Html => page(
            template.ok_or("No report page to put the result into.")?,
            &data,
            look,
        ),
    }
}

/// The template with the data, theme and palette at its markers.
fn page(template: &str, data: &str, look: Look) -> Result<String, String> {
    let name = |value: &str| {
        value
            .chars()
            .all(|c| c.is_ascii_lowercase() || c == '-')
            .then(|| value.to_string())
            .ok_or_else(|| format!("{value} is no theme or palette id."))
    };
    // the build and the formatter may put space around it, which the JSON allows
    let slot = "__DSP_REPORT_DATA__";
    if !template.contains(slot) {
        return Err("The report page has no place for the result.".into());
    }
    // no text of the data may end the script element
    let data = data.replace('<', "\\u003c");
    Ok(template
        .replacen("__DSP_THEME__", &name(look.theme)?, 1)
        .replacen("__DSP_PALETTE__", &name(look.palette)?, 1)
        .replacen(slot, &data, 1))
}
