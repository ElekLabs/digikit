//! Which voice terms a request is judged by. A device report says them itself, on its `core.dsp_cost` entry: `voiceOffset`, what the system package
//! that answered adds to a machine's claim per voice (`VoiceTerms::offset`; 0 for a package before it had terms), and `fwId`, the identity of the
//! firmware (a hand-made request may name the `device` instead), which gives the device's voices. A request without `voiceOffset` is not a report:
//! its pools and claims stand as given.

use dkrt_fit::{Pool, VoiceTerms};
use dkrt_sdk::proto::*;
use patchkit_firmware::devdata;
use serde_json::Value;

/// The owner hash of the core pools.
const CORE: u32 = dkheader::name_hash("core");

/// The rule of one request.
#[derive(Clone, Copy)]
pub(super) enum DeviceRule {
    /// Not a device report.
    AsGiven,
    /// A report of a device this build does not know: what a machine takes cannot be said.
    Unknown,
    /// The device's voices and the terms its package counts with; `update`: the terms this digikit's package would bring, when that package has none.
    Device {
        voices: u32,
        terms: VoiceTerms,
        update: Option<VoiceTerms>,
    },
}

fn is_dsp_cost(owner: &Value, name: &Value) -> bool {
    owner.as_u64() == Some(u64::from(CORE))
        && name.as_u64() == Some(u64::from(CORE_POOLS[CORE_POOL_DSP_COST].0))
}

impl DeviceRule {
    pub(super) fn of(pools: &Value) -> DeviceRule {
        let Some(report) = pools.as_array().and_then(|a| {
            a.iter()
                .find(|p| is_dsp_cost(&p["owner"], &p["name"]) && p["voiceOffset"].is_i64())
        }) else {
            return DeviceRule::AsGiven;
        };
        let short = report["device"].as_str().map(str::to_string).or_else(|| {
            report["fwId"]
                .as_str()
                .and_then(devdata::device_of_firmware)
        });
        let device = short.and_then(|short| {
            let value =
                |key| devdata::profile_value(&short, key).and_then(|v| u32::try_from(v).ok());
            Some((value("dsp_voices")?, value("id")?))
        });
        match device {
            Some((voices, id)) if voices != 0 => {
                let offset = report["voiceOffset"].as_i64().unwrap_or(0) as i32;
                let shipped = VoiceTerms::of_profile(dkrt_abi::profiles::limits(id));
                DeviceRule::Device {
                    voices,
                    terms: VoiceTerms::of_offset(offset),
                    update: (offset == 0).then_some(shipped),
                }
            }
            _ => DeviceRule::Unknown,
        }
    }

    /// The terms a claim read from a file takes.
    pub(super) fn terms(&self) -> VoiceTerms {
        match *self {
            DeviceRule::Device { terms, .. } => terms,
            _ => VoiceTerms::NONE,
        }
    }

    /// Gives the voices' pool its scale, the device's voices (CAPACITY does not carry it).
    pub(super) fn scale(&self, pools: &mut [Pool]) {
        let DeviceRule::Device { voices, .. } = *self else {
            return;
        };
        for p in pools {
            if (p.row.owner, p.row.name) == dkheader::POOL_DSP_COST_VOICE {
                p.shape.scale = voices;
            }
        }
    }

    /// Whether a machine of this request cannot be judged.
    pub(super) fn is_unknown(&self) -> bool {
        matches!(self, DeviceRule::Unknown)
    }

    /// The rule an update of the device's package would bring; `None` when its package has terms already or the device is not known.
    pub(super) fn updated(&self) -> Option<DeviceRule> {
        match *self {
            DeviceRule::Device {
                voices,
                update: Some(terms),
                ..
            } => Some(DeviceRule::Device {
                voices,
                terms,
                update: None,
            }),
            _ => None,
        }
    }

    /// Restates the loaded machines of a report of an older package as the updated package would count them.
    pub(super) fn restate(&self, pools: &mut [Pool]) {
        let terms = self.terms();
        let Some(i) = pools
            .iter()
            .position(|p| (p.row.owner, p.row.name) == dkheader::POOL_DSP_COST_VOICE)
        else {
            return;
        };
        let row = &mut pools[i].row;
        let was = row.used;
        row.largest = terms.claim(row.largest);
        row.used = row.largest.saturating_mul(pools[i].shape.scale);
        let now = pools[i].row.used;
        if let Some(load) = pools
            .iter_mut()
            .find(|p| p.row.owner == CORE && p.row.name == CORE_POOLS[CORE_POOL_DSP_COST].0)
        {
            load.row.used = load.row.used.saturating_sub(was).saturating_add(now);
        }
    }
}
