//! `[modules.feel]` of a device file: how the stock encoder turns a module's parameter row (docs/findings/201-stock-encoder-filter.md). The classes are the
//! stock row configs, the roles say which class, count factors and word scale each role of a module parameter takes. Read by `patchkit gen` for the machines service's tables.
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

/// The feel of one role: the class, the factors the counts of a normal and of a coarse event get, and `word_scale`, the module words of one unit of the stock row's value (1: the
/// stock row holds words like a module's; 256: it holds whole units, as the sample slot does).
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct FeelRole {
    pub class: String,
    pub mult: i64,
    pub coarse_mult: i64,
    #[serde(default = "one")]
    pub word_scale: i64,
}

fn one() -> i64 {
    1
}

/// `[modules.feel]`: the classes by name and the roles by name (the `[modules.templates]` names and `slot`).
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FeelModel {
    pub classes: BTreeMap<String, FeelClass>,
    pub roles: BTreeMap<String, FeelRole>,
}
