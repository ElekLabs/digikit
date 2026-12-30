//! One parameter of a generator, checked: a number in a range, or a choice among labels.

use super::declaration::{RawKind, RawParam};
use super::limits::{CHOICES_MAX, LABEL_MAX_BYTES};
use super::text;
use crate::build::workbench::label::Label;
use crate::error::*;
use std::collections::HashSet;

/// The longest a track can be: the most `max = "length"` ever gives.
pub(super) const LENGTH_MAX: i32 = 128;

/// The largest value of a number: fixed, or the length of the track the generator plays on (1 to `LENGTH_MAX`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Max {
    Fixed(i32),
    Length,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum ParamKind {
    Value { min: i32, max: Max, default: i32 },
    Choice { labels: Vec<Label>, default: usize },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Param {
    name: String,
    label: String,
    kind: ParamKind,
}

impl Param {
    /// The checked parameter of a declared one. The error names the parameter.
    pub(super) fn parse(raw: &RawParam) -> Result<Param> {
        let name = &raw.name;
        let fail = |e: Error| err!("param {name:?}: {e}");
        text::name("name", name)?;
        text::plain("label", &raw.label, LABEL_MAX_BYTES).map_err(fail)?;
        let allowed: &[&str] = match raw.kind {
            RawKind::Value => &["min", "max", "default"],
            RawKind::Choice => &["choices", "default"],
        };
        for (field, set) in [
            ("min", raw.min.is_some()),
            ("max", raw.max.is_some()),
            ("choices", raw.choices.is_some()),
        ] {
            if set && !allowed.contains(&field) {
                return Err(err!(
                    "param {name:?}: {field} does not apply to kind {}",
                    raw.kind.name()
                ));
            }
        }
        let kind = match raw.kind {
            RawKind::Value => Self::value(raw)?,
            RawKind::Choice => Self::choice(raw)?,
        };
        Ok(Param {
            name: name.clone(),
            label: raw.label.clone(),
            kind,
        })
    }

    fn value(raw: &RawParam) -> Result<ParamKind> {
        let name = &raw.name;
        let (Some(min), Some(max)) = (raw.min, raw.max.as_ref()) else {
            return Err(err!("param {name:?}: a value needs min and max"));
        };
        let max = match max {
            toml::Value::Integer(n) => Max::Fixed(
                i32::try_from(*n).map_err(|_| err!("param {name:?}: max {n} is out of range"))?,
            ),
            toml::Value::String(word) if word == "length" => Max::Length,
            other => {
                return Err(err!(
                    "param {name:?}: max must be a number or \"length\" (the length of the track), not {other}"
                ));
            }
        };
        let top = match max {
            Max::Fixed(top) => top,
            Max::Length => {
                if !(0..=1).contains(&min) {
                    return Err(err!(
                        "param {name:?}: min {min} must be 0 or 1 when max is \"length\" (a track has 1 to {LENGTH_MAX} steps)"
                    ));
                }
                LENGTH_MAX
            }
        };
        if min > top {
            return Err(err!("param {name:?}: min {min} is above max {top}"));
        }
        let Some(toml::Value::Integer(default)) = raw.default else {
            return Err(err!("param {name:?}: a value needs an integer default"));
        };
        if !(i64::from(min)..=i64::from(top)).contains(&default) {
            return Err(err!(
                "param {name:?}: default {default} is outside {min} to {}",
                match max {
                    Max::Fixed(top) => top.to_string(),
                    Max::Length => format!("{top}, the longest track"),
                }
            ));
        }
        Ok(ParamKind::Value {
            min,
            max,
            default: default as i32,
        })
    }

    fn choice(raw: &RawParam) -> Result<ParamKind> {
        let name = &raw.name;
        let texts = raw.choices.as_deref().unwrap_or_default();
        if !(1..=CHOICES_MAX).contains(&texts.len()) {
            return Err(err!(
                "param {name:?}: choices must hold 1 to {CHOICES_MAX} labels"
            ));
        }
        let mut seen = HashSet::new();
        let mut labels = vec![];
        for choice in texts {
            if !seen.insert(choice.as_str()) {
                return Err(err!("param {name:?}: duplicate choice {choice:?}"));
            }
            text::plain("choice", choice, LABEL_MAX_BYTES)
                .map_err(|e| err!("param {name:?}: {e}"))?;
            labels.push(Label::new(choice).map_err(|e| err!("param {name:?}: {e}"))?);
        }
        let Some(toml::Value::String(default)) = &raw.default else {
            return Err(err!("param {name:?}: a choice needs a default label"));
        };
        let default = texts
            .iter()
            .position(|t| t == default)
            .ok_or_else(|| err!("param {name:?}: default {default:?} is not one of the choices"))?;
        Ok(ParamKind::Choice { labels, default })
    }

    pub(super) fn name(&self) -> &str {
        &self.name
    }

    pub(super) fn label(&self) -> &str {
        &self.label
    }

    pub(super) fn kind(&self) -> &ParamKind {
        &self.kind
    }

    /// The range of the stored value (what the device holds a value to when it reads it): for `max = "length"` up to the longest track. The wrapper holds such a value to the track's length besides.
    pub(super) fn range(&self) -> (i32, i32) {
        match &self.kind {
            ParamKind::Value { min, max, .. } => (
                *min,
                match max {
                    Max::Fixed(top) => *top,
                    Max::Length => LENGTH_MAX,
                },
            ),
            ParamKind::Choice { labels, .. } => (0, labels.len() as i32 - 1),
        }
    }

    /// The default as a number: the value, or the index of the label.
    pub(super) fn default(&self) -> i32 {
        match &self.kind {
            ParamKind::Value { default, .. } => *default,
            ParamKind::Choice { default, .. } => *default as i32,
        }
    }
}
