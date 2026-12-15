//! `[modules.feel]` of a device file: how the stock encoder turns a module's parameter row (docs/findings/201-stock-encoder-filter.md). The classes are the
//! stock row configs, the rows say which class and which count factors each parameter template takes. Read by `patchkit gen` for the machines service's tables.
use serde::Deserialize;
use std::collections::BTreeMap;

/// One part (normal or coarse) of a class: the stock `(p0, div, step)` triple and the x256 output flag.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct FeelPart {
    pub accel: i64,
    pub divisor: i64,
    pub step: i64,
    pub x256: bool,
}

/// A stock row config: the lockout switch and its two parts.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct FeelClass {
    pub nolock: bool,
    pub normal: FeelPart,
    pub coarse: FeelPart,
}

/// The class of a template and the factors the row template gives the counts of a normal and of a coarse event.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct FeelRow {
    pub class: String,
    pub mult: i64,
    pub coarse_mult: i64,
}

/// `[modules.feel]`: the classes by name and the rows by `[modules.templates]` name.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FeelModel {
    pub classes: BTreeMap<String, FeelClass>,
    pub rows: BTreeMap<String, FeelRow>,
}
