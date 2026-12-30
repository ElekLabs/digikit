//! `[modules.feel]` of a device file: how the stock encoder turns a module's parameter row (docs/findings/201-stock-encoder-filter.md). The classes are
//! defined once here ([`stock_class`]): A, B and D are the stock row configs, the same bytes on all three firmware images; X3 is stock on the DT2 and DN2 and a digikit choice on the
//! Syntakt, which has no such object (finding 201); a device file's roles say which class, count factors and word scale each role of a module parameter takes. Read by `patchkit gen` for the machines service's tables.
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

/// `[modules.feel]`: the roles by name (the `[modules.templates]` names and `slot`); a role names one of the stock classes.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FeelModel {
    pub roles: BTreeMap<String, FeelRole>,
}

const fn part(accel: i64, divisor: i64, step: i64, x256: bool) -> FeelPart {
    FeelPart {
        accel,
        divisor,
        step,
        x256,
    }
}

/// The stock row configs a role can take (finding 201 section 2: A, B and D are byte-identical on the DT2, DN2 and ST images; X3 is stock on the DT2 and DN2 only, and the Syntakt takes it as a digikit choice; only the classes the roles use are here:
/// the stepped note rows X1 and the DN2-only C are used by no role).
const STOCK_CLASSES: [(&str, FeelClass); 4] = [
    (
        "A",
        FeelClass {
            nolock: true,
            normal: part(18, 1, 1, false),
            coarse: part(2, 3, 1, true),
        },
    ),
    (
        "B",
        FeelClass {
            nolock: true,
            normal: part(2, 3, 1, true),
            coarse: part(2, 3, 4, true),
        },
    ),
    (
        "D",
        FeelClass {
            nolock: false,
            normal: part(0, 6, 1, true),
            coarse: part(0, 6, 4, true),
        },
    ),
    (
        "X3",
        FeelClass {
            nolock: false,
            normal: part(1, 4, 1, false),
            coarse: part(1, 4, 4, false),
        },
    ),
];

/// The class named `name` (`A`, `B`, `D`: stock on all three images; `X3`: stock on the DT2 and DN2, a digikit choice on the Syntakt), or `None`.
pub fn stock_class(name: &str) -> Option<FeelClass> {
    STOCK_CLASSES
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, c)| *c)
}
