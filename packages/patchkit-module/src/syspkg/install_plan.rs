//! Transport-independent system package installation order.

use super::envelope::PackageFacts;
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
    FlashNeeded,
    AlreadyHealthy,
    RecoveryRequired,
}

impl fmt::Display for InstallRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::FlashNeeded => f.write_str(FLASH_NEEDED),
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
    if flash == FlashAdvice::Needed {
        return Err(InstallRefusal::FlashNeeded);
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

/// The text for the user when the flashed core cannot run the package.
pub const FLASH_NEEDED: &str = "Flash needed. The flashed part on this device cannot run this update, or it is not known which one it has. \
     Flash this release's firmware to the device first.";

/// What a host does about the flashed core before it installs the package.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlashAdvice {
    /// The package runs on the core: install it.
    Install,
    /// The package does not list the core.
    Needed,
}

/// A flashed core as INFO reports it: the packed version (`major << 16 | minor << 8 | patch`) and the name of its identity record, 16 hex
/// digits. A core without the record reports no name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Core<'a> {
    pub version: u32,
    pub name: Option<&'a str>,
}

impl Core<'_> {
    /// How a package's list writes this core: by its name, or by its release's version when it has no record.
    fn listed_as(&self) -> String {
        let v = self.version;
        match self.name {
            Some(name) => name.to_string(),
            None => format!("{}.{}.{}", v >> 16, (v >> 8) & 0xff, v & 0xff),
        }
    }
}

/// The rule: is the device's core in the list of the package that is to be installed? `device` is the name INFO reports, `facts` the JSON
/// of the package's envelope (none for a package without them).
pub fn flash_advice(
    core: Core,
    facts: Option<&str>,
    device: &str,
) -> crate::error::Result<FlashAdvice> {
    let facts: Option<PackageFacts> = facts
        .map(serde_json::from_str)
        .transpose()
        .map_err(|e| crate::error::Error(format!("the system package's flash facts: {e}")))?;
    // INFO's name may carry a suffix (`dt2-...`)
    let short = device.split('-').next().unwrap_or_default().to_ascii_lowercase();
    let listed = facts
        .and_then(|f| f.cores.get(&short).map(|c| c.contains(&core.listed_as())))
        .unwrap_or(false);
    Ok(if listed {
        FlashAdvice::Install
    } else {
        FlashAdvice::Needed
    })
}

#[cfg(test)]
mod tests {
    use super::{Core, FlashAdvice, flash_advice};
    use super::{InstallAction::*, InstallRefusal::*, install_plan};

    const FACTS: &str = r#"{"cores":{"dt2":["0.21.7","00112233aabbccdd"]}}"#;

    #[test]
    fn a_core_that_the_package_lists_installs_and_any_other_needs_a_flash() {
        let advice = |version, name, facts, device| {
            flash_advice(Core { version, name }, facts, device).unwrap()
        };
        use FlashAdvice::{Install, Needed};
        let listed = Some("00112233aabbccdd");
        assert_eq!(advice(0x1507, None, Some(FACTS), "dt2"), Install);
        assert_eq!(advice(0x1508, listed, Some(FACTS), "DT2-1.17"), Install);
        // another release without a record, another core, also an older one, and a core that was never named
        assert_eq!(advice(0x1508, None, Some(FACTS), "dt2"), Needed);
        assert_eq!(advice(0x1507, Some("ffff000000000000"), Some(FACTS), "dt2"), Needed);
        assert_eq!(advice(0x1507, Some("0000000000000000"), Some(FACTS), "dt2"), Needed);
        assert_eq!(advice(0x1508, listed, Some(FACTS), "dn2"), Needed);
        assert_eq!(advice(0x1508, listed, None, "dt2"), Needed);
        assert_eq!(
            install_plan(Needed, false, true, false),
            Err(FlashNeeded)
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
