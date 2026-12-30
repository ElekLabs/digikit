//! Transport-independent system package installation order.

use serde::Serialize;
use std::fmt;

/// Steps an installer executes in order. Snake-case names are the transport API.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum InstallAction {
    Put,
    Verify,
    Retry,
    Restart,
    WaitForBoot,
    ConfirmSupport,
}

/// When package installation needs a different entry point or is already healthy.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum InstallRefusal {
    /// The flashed core cannot run the package.
    FlashNeeded(FlashNeed),
    AlreadyHealthy,
    RecoveryRequired,
}

impl fmt::Display for InstallRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::FlashNeeded(need) => {
                f.write_str(&FlashAdvice::Needed(*need).text().unwrap_or_default())
            }
            Self::AlreadyHealthy => f.write_str("The target already has module support."),
            Self::RecoveryRequired => {
                f.write_str(
                "The verified system package needs a retry. Choose Transfer → Modules → Install system package.",
            )
            }
        }
    }
}

impl std::error::Error for InstallRefusal {}

/// Plan installation from checked target facts: first whether the flashed core runs the package (`flash`), then the card. Matching bytes
/// require a fresh full-file VERIFY.
///
/// A successful empty plan means the matching package is already active. On a replacement,
/// a previously active package requires evidence of a new boot before MODULES can confirm success.
pub fn install_plan(
    flash: FlashAdvice,
    repair: bool,
    module_support: bool,
    verified_package_on_card: bool,
) -> Result<&'static [InstallAction], InstallRefusal> {
    use InstallAction::*;
    if let FlashAdvice::Needed(need) = flash {
        return Err(InstallRefusal::FlashNeeded(need));
    }
    match (repair, module_support, verified_package_on_card) {
        (true, true, _) => Err(InstallRefusal::AlreadyHealthy),
        (false, true, true) => Ok(&[]),
        (false, true, false) => Ok(&[Put, Verify, Restart, WaitForBoot, ConfirmSupport]),
        (false, false, true) => Err(InstallRefusal::RecoveryRequired),
        (true, false, true) => Ok(&[Retry, Restart, ConfirmSupport]),
        (_, false, false) => Ok(&[Put, Verify, Restart, ConfirmSupport]),
    }
}

/// What a host does about the flashed core before it installs the package.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FlashAdvice {
    /// The package runs on the core: install it.
    Install,
    /// The package runs on the core, and the flashed part has a change that users benefit from: a flash is offered with this text.
    Offered(String),
    /// The core cannot run the package.
    Needed(FlashNeed),
}

/// Why a flash is needed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FlashNeed {
    UnknownCore,
    OlderThanFloor,
    NewerCore,
}

impl FlashAdvice {
    /// The text for the user; none when there is nothing to say.
    pub fn text(&self) -> Option<String> {
        let need = match self {
            Self::Install => return None,
            Self::Offered(offer) => return Some(format!("A flash is offered. {offer}")),
            Self::Needed(FlashNeed::UnknownCore) => "The firmware on this device is not known.",
            Self::Needed(FlashNeed::OlderThanFloor) => {
                "The flashed part on this device is too old for this update."
            }
            Self::Needed(FlashNeed::NewerCore) => {
                "The flashed part on this device is newer than this update."
            }
        };
        Some(format!("Flash needed. {need} Flash it from the Firmware page."))
    }
}

/// What the rule knows of a device's record (`[flash.DEVICE]`), its versions packed.
pub struct FlashRecord<'a> {
    pub floor: u32,
    pub offered: u32,
    pub offer: Option<&'a str>,
}

/// The rule, for a core of version `core` (INFO; none when unknown), the package of version `package` and the device's record (none for a device
/// with no record). Versions are packed, `major << 16 | minor << 8 | patch`. A minor version may break (0.x), so a core of a newer minor than
/// the package is not known to run it.
pub fn flash_advice(core: Option<u32>, package: u32, record: Option<FlashRecord>) -> FlashAdvice {
    let (Some(core), Some(record)) = (core, record) else {
        return FlashAdvice::Needed(FlashNeed::UnknownCore);
    };
    if core < record.floor {
        FlashAdvice::Needed(FlashNeed::OlderThanFloor)
    } else if core >> 8 > package >> 8 {
        FlashAdvice::Needed(FlashNeed::NewerCore)
    } else {
        match record.offer {
            Some(offer) if core < record.offered => FlashAdvice::Offered(offer.to_string()),
            _ => FlashAdvice::Install,
        }
    }
}

/// [`flash_advice`] with the records of this build's contract. `device` is the short name INFO reports, in any case.
pub fn flash_advice_for(device: &str, core: Option<u32>, package: u32) -> crate::error::Result<FlashAdvice> {
    let records = patchkit_contract::flash_floor::read(&dkdecl::Decl::embedded())
        .map_err(|e| crate::error::Error(e.to_string()))?;
    // INFO's name may carry a suffix (`dt2-...`); the record's key is the device's short name
    let short = device.split('-').next().unwrap_or_default().to_ascii_lowercase();
    let record = match records.get(&short) {
        Some(r) => Some(FlashRecord {
            floor: crate::dkm::parse_version(&r.floor)?,
            offered: crate::dkm::parse_version(&r.offered)?,
            offer: r.offer.as_deref(),
        }),
        None => None,
    };
    Ok(flash_advice(core, package, record))
}

#[cfg(test)]
mod tests {
    use super::{InstallAction::*, InstallRefusal::*, install_plan};
    use super::{FlashAdvice, FlashNeed, FlashRecord, flash_advice};

    #[test]
    fn a_flash_is_needed_only_when_the_core_cannot_run_the_package() {
        let v = |minor: u32, patch: u32| minor << 8 | patch;
        let record = || {
            Some(FlashRecord {
                floor: v(21, 4),
                offered: v(21, 6),
                offer: Some("A fix."),
            })
        };
        let package = v(21, 9);
        for (core, want) in [
            (None, FlashAdvice::Needed(FlashNeed::UnknownCore)),
            (Some(v(20, 9)), FlashAdvice::Needed(FlashNeed::OlderThanFloor)),
            (Some(v(21, 3)), FlashAdvice::Needed(FlashNeed::OlderThanFloor)),
            (Some(v(21, 4)), FlashAdvice::Offered("A fix.".into())),
            (Some(v(21, 6)), FlashAdvice::Install),
            (Some(v(21, 9)), FlashAdvice::Install),
            (Some(v(21, 12)), FlashAdvice::Install),
            (Some(v(22, 0)), FlashAdvice::Needed(FlashNeed::NewerCore)),
        ] {
            assert_eq!(flash_advice(core, package, record()), want, "core {core:?}");
        }
        assert_eq!(
            flash_advice(Some(package), package, None),
            FlashAdvice::Needed(FlashNeed::UnknownCore)
        );
        let need = FlashAdvice::Needed(FlashNeed::OlderThanFloor);
        assert_eq!(
            install_plan(need, false, true, false),
            Err(FlashNeeded(FlashNeed::OlderThanFloor))
        );
    }

    #[test]
    fn healthy_recovery_is_refused_and_verified_automatic_install_is_a_no_op() {
        assert_eq!(install_plan(FlashAdvice::Install, true, true, false), Err(AlreadyHealthy));
        assert_eq!(install_plan(FlashAdvice::Install, true, true, true), Err(AlreadyHealthy));
        assert_eq!(install_plan(FlashAdvice::Install, false, true, true), Ok([].as_slice()));
    }

    #[test]
    fn replacing_a_package_checks_the_whole_write_before_restarting() {
        assert_eq!(
            install_plan(FlashAdvice::Install, false, true, false),
            Ok([Put, Verify, Restart, WaitForBoot, ConfirmSupport].as_slice()),
        );
        for repair in [false, true] {
            assert_eq!(
                install_plan(FlashAdvice::Install, repair, false, false),
                Ok([Put, Verify, Restart, ConfirmSupport].as_slice()),
            );
        }
    }

    #[test]
    fn retrying_a_verified_but_inactive_package_requires_explicit_recovery() {
        assert_eq!(install_plan(FlashAdvice::Install, false, false, true), Err(RecoveryRequired));
        assert_eq!(
            install_plan(FlashAdvice::Install, true, false, true),
            Ok([Retry, Restart, ConfirmSupport].as_slice()),
        );
    }
}
