//! The text of a `generator.toml` as serde reads it. Nothing is checked here: `Generator::parse` turns it into a checked generator.

use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RawGenerator {
    pub(super) name: String,
    pub(super) label: String,
    pub(super) description: String,
    #[serde(default)]
    pub(super) param: Vec<RawParam>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RawParam {
    pub(super) name: String,
    pub(super) label: String,
    pub(super) kind: RawKind,
    pub(super) min: Option<i32>,
    /// A number, or the word `length` (the track's length).
    pub(super) max: Option<toml::Value>,
    pub(super) choices: Option<Vec<String>>,
    pub(super) default: Option<toml::Value>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum RawKind {
    Value,
    Choice,
}

impl RawKind {
    pub(super) fn name(self) -> &'static str {
        match self {
            RawKind::Value => "value",
            RawKind::Choice => "choice",
        }
    }
}
