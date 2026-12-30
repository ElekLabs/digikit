//! One measured value and what it is of. A measurement holds no limit: an expectation judges it.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    health::{Check, Reading},
    motion::Row,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Test {
    Conformance,
    KnobMovement,
    ModuleCheck,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum State {
    Measured,
    /// The movement adds nothing over what the sound holds at rest.
    Unchanged,
    NotMeasured,
    /// A value that is reported and not judged: the check has nothing to say about this case.
    NotApplicable,
    /// Zipper noise of a knob that moves in steps.
    Stepped,
    /// Click and zipper noise of a pitch knob: the measures count the new pitch as a fault.
    Pitch,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Measurement {
    pub(crate) test: Test,
    pub(crate) check: String,
    pub(crate) knob: Option<String>,
    pub(crate) device: String,
    pub(crate) state: State,
    pub(crate) value: f64,
    /// The value with its unit; for one that was not measured, the reason.
    pub(crate) text: String,
    /// Device, sound and motion.
    pub(crate) detail: String,
    /// The part of the signal that the value is, for a measure that has one (the DC offset).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) share: Option<f64>,
}

/// The dropout, click and zipper values of one knob row.
pub(crate) fn of_row(row: &Row) -> [Measurement; 3] {
    let faults = row.measured();
    let measurement = |check: Check, found: Result<(State, f64), &str>| {
        let (state, value, text) = match found {
            Ok((state, value)) => (state, value, format!("{value:.0} dB")),
            Err(reason) => (State::NotMeasured, 0.0, reason.into()),
        };
        Measurement {
            test: Test::KnobMovement,
            check: check.name().into(),
            knob: Some(row.knob.clone()),
            device: row.device.clone(),
            state,
            value,
            text,
            detail: format!("{}, {}, {}", row.device, row.stimulus, row.motion),
            share: None,
        }
    };
    // noise in the rests hides an added one
    let noise = |check: Check, fault: Option<crate::measure::Fault>, blind: bool| {
        let found = match fault {
            None => Err(row.unjudged().unwrap_or("not measured")),
            Some(_) if blind => Err("the sound hides it"),
            Some(fault) if fault.added() => Ok((State::Measured, fault.moving_db)),
            Some(fault) => Ok((State::Unchanged, fault.moving_db)),
        };
        measurement(check, found)
    };
    let (click_blind, zipper_blind) = row.blind();
    let dip = match faults {
        // a struck sound ends on its own
        _ if row.struck => Err("the sound ends on its own"),
        None => Err(row.unjudged().unwrap_or("not measured")),
        Some(f) => f
            .dip_db
            .map(|db| (State::Measured, db))
            .ok_or("no rest to compare with"),
    };
    let mut zipper = noise(Check::Zipper, faults.map(|f| f.zipper), zipper_blind);
    if row.stepped {
        zipper.state = State::Stepped;
        zipper.text = "stepped".into();
    }
    let mut click = noise(Check::Click, faults.map(|f| f.click), click_blind);
    if row.pitch {
        for fault in [&mut click, &mut zipper] {
            fault.state = State::Pitch;
            fault.text = "pitch knob".into();
        }
    }
    [measurement(Check::Dropout, dip), click, zipper]
}

pub(crate) fn of_reading(reading: &Reading) -> Measurement {
    Measurement {
        test: Test::ModuleCheck,
        check: reading.check.name().into(),
        knob: None,
        device: reading.device.clone(),
        state: reading.state,
        value: reading.rank,
        text: reading.value.clone(),
        detail: format!("{}, {}", reading.device, reading.on),
        share: reading.share,
    }
}

/// The failed cases of each kind of conformance check of one device.
pub(crate) fn of_conformance(device: &str, result: &Result<Value, String>) -> Vec<Measurement> {
    let measurement = |check: &str, state, value: f64, text: String| Measurement {
        test: Test::Conformance,
        check: check.into(),
        knob: None,
        device: device.into(),
        state,
        value,
        text,
        detail: device.into(),
        share: None,
    };
    let not_run =
        |message: &str| measurement("Conformance", State::NotMeasured, 0.0, message.into());
    let result = match result {
        Ok(result) => result,
        Err(message) => return vec![not_run(message)],
    };
    // kind -> (passed, failed, the first failure)
    let mut kinds: BTreeMap<&str, (usize, usize, String)> = BTreeMap::new();
    let mut errors = Vec::new();
    for case in result["cases"].as_array().into_iter().flatten() {
        if case["status"] == "error" {
            errors.push(case["message"].as_str().unwrap_or("a case did not run"));
        }
        for check in case["checks"].as_array().into_iter().flatten() {
            let kind = check["kind"]
                .as_str()
                .or_else(|| check["name"].as_str())
                .unwrap_or("check");
            let entry = kinds.entry(kind).or_default();
            if check["ok"] == true {
                entry.0 += 1;
            } else {
                entry.1 += 1;
                if entry.2.is_empty() {
                    let name = case["case"].as_str().unwrap_or("case");
                    let why = check["message"].as_str().unwrap_or("failed");
                    entry.2 = format!("{name}: {why}");
                }
            }
        }
    }
    let mut out: Vec<Measurement> = kinds
        .into_iter()
        .map(|(kind, (passed, failed, first))| {
            let mut name = kind.to_string();
            name[..1].make_ascii_uppercase();
            let text = if failed > 0 {
                format!("{failed} of {} cases failed. {first}", passed + failed)
            } else {
                format!("{passed} cases")
            };
            measurement(&name, State::Measured, failed as f64, text)
        })
        .collect();
    if let Some(first) = errors.first() {
        out.push(not_run(first));
    } else if out.is_empty() {
        out.push(not_run(result["message"].as_str().unwrap_or("no case ran")));
    }
    out
}
