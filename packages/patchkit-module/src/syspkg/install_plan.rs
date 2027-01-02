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
    // a package that is installed, verified and running needs nothing: there is no question to ask
    if !repair && module_support && verified_package_on_card {
        return Ok(&[]);
    }
    if flash == FlashAdvice::Needed {
        return Err(InstallRefusal::FlashNeeded);
    }
    match (repair, module_support, verified_package_on_card) {
        (true, true, _) => Err(InstallRefusal::AlreadyHealthy),
        (false, true, true) => unreachable!("answered above"),
        (false, true, false) => Ok(&[Put, Verify, Restart, WaitForBoot, ConfirmSupport]),
        (false, false, true) => Err(InstallRefusal::RecoveryRequired),
        (true, false, true) => Ok(&[Retry, Restart, ConfirmSupport]),
        (_, false, false) => Ok(&[Put, Verify, Restart, ConfirmSupport]),
    }
}

/// The text for the user when the flashed core cannot run the package.
pub const FLASH_NEEDED: &str =
    "The firmware on this device cannot run this update. Flash this release's firmware first.";

/// What a host's planner is told: the steps, or that the flashed core cannot run the package. A host reads the field, never a text.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub enum Answer {
    #[serde(rename = "actions")]
    Actions(&'static [InstallAction]),
    #[serde(rename = "flashNeeded")]
    FlashNeeded(&'static str),
}

/// `install_plan` as a host reads it: the other refusals are errors.
pub fn answer(
    plan: Result<&'static [InstallAction], InstallRefusal>,
) -> Result<Answer, InstallRefusal> {
    match plan {
        Ok(actions) => Ok(Answer::Actions(actions)),
        Err(InstallRefusal::FlashNeeded) => Ok(Answer::FlashNeeded(FLASH_NEEDED)),
        Err(refusal) => Err(refusal),
    }
}

/// What a host does about the flashed core before it installs the package.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlashAdvice {
    /// The package runs on the core: install it.
    Install,
    /// The package does not list the core.
    Needed,
}

/// A flashed core as INFO reports it: from its identity record, its name and what it was built from, and the id of the flashed image, 16 hex
/// digits each. A core without the record reports the image id only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Core<'a> {
    pub name: Option<&'a str>,
    pub built: Option<&'a str>,
    pub image: Option<&'a str>,
}

impl Core<'_> {
    /// How a package's list writes this core: by its name, or, when it has no record, by the id of the image it was flashed with. A version
    /// says nothing of what a core is: many builds report the same one.
    fn listed_as(&self) -> Option<String> {
        match self.name {
            Some(name) => Some(name.to_string()),
            None => self.image.map(|id| format!("image:{id}")),
        }
    }
}

/// The rule: the core and the package were built from the same source, or the package lists the core. `device` is the name INFO reports,
/// `facts` the JSON of the package's envelope (none for a package without them).
pub fn flash_advice(
    core: Core,
    facts: Option<&str>,
    device: &str,
) -> crate::error::Result<FlashAdvice> {
    let facts: PackageFacts = facts
        .map(serde_json::from_str)
        .transpose()
        .map_err(|e| crate::error::Error(format!("the system package's flash facts: {e}")))?
        .unwrap_or_default();
    // INFO's name may carry a suffix (`dt2-...`)
    let short = device
        .split('-')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    let together = core
        .built
        .is_some_and(|built| facts.built.get(&short).is_some_and(|b| b == built));
    let listed = facts
        .cores
        .get(&short)
        .zip(core.listed_as())
        .is_some_and(|(c, core)| c.contains(&core));
    Ok(if together || listed {
        FlashAdvice::Install
    } else {
        FlashAdvice::Needed
    })
}

#[cfg(test)]
mod tests {
    use super::{Core, FlashAdvice, flash_advice};
    use super::{InstallAction::*, InstallRefusal::*, install_plan};

    const FACTS: &str = r#"{"built":{"dt2":"b1"},"cores":{"dt2":["image:aa","00112233aabbccdd"]}}"#;

    #[test]
    fn a_core_built_with_the_package_or_listed_by_it_installs_and_any_other_needs_a_flash() {
        use FlashAdvice::{Install, Needed};
        let declared = Some("00112233aabbccdd");
        let only_built = Some(r#"{"built":{"dt2":"b1"}}"#);
        let both = Some(FACTS);
        for (why, name, built, image, facts, device, want) in [
            (
                "built together, not declared",
                Some("ff"),
                Some("b1"),
                None,
                both,
                "dt2",
                Install,
            ),
            (
                "declared, built apart",
                declared,
                Some("b0"),
                None,
                both,
                "DT2-1.17",
                Install,
            ),
            (
                "neither",
                Some("ff"),
                Some("b0"),
                Some("aa"),
                both,
                "dt2",
                Needed,
            ),
            (
                "built together for another device",
                Some("ff"),
                Some("b1"),
                None,
                both,
                "dn2",
                Needed,
            ),
            (
                "no record, a proven image",
                None,
                None,
                Some("aa"),
                both,
                "dt2",
                Install,
            ),
            (
                "no record, another image",
                None,
                None,
                Some("bb"),
                both,
                "dt2",
                Needed,
            ),
            (
                "no record, no image id",
                None,
                None,
                None,
                both,
                "dt2",
                Needed,
            ),
            (
                "no list, built together",
                Some("ff"),
                Some("b1"),
                None,
                only_built,
                "dt2",
                Install,
            ),
            (
                "no list, no record",
                None,
                None,
                Some("aa"),
                only_built,
                "dt2",
                Needed,
            ),
            ("no facts", declared, Some("b1"), None, None, "dt2", Needed),
        ] {
            let core = Core { name, built, image };
            assert_eq!(flash_advice(core, facts, device).unwrap(), want, "{why}");
        }
    }

    #[test]
    fn a_package_that_runs_is_never_refused_and_anything_else_is_when_a_flash_is_needed() {
        use FlashAdvice::Needed;
        assert_eq!(install_plan(Needed, false, true, true), Ok([].as_slice()));
        assert_eq!(install_plan(Needed, false, true, false), Err(FlashNeeded));
        assert_eq!(install_plan(Needed, false, false, true), Err(FlashNeeded));
    }

    #[test]
    fn healthy_recovery_is_refused_and_verified_automatic_install_is_a_no_op() {
        assert_eq!(
            install_plan(FlashAdvice::Install, true, true, false),
            Err(AlreadyHealthy)
        );
        assert_eq!(
            install_plan(FlashAdvice::Install, true, true, true),
            Err(AlreadyHealthy)
        );
        assert_eq!(
            install_plan(FlashAdvice::Install, false, true, true),
            Ok([].as_slice())
        );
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
        assert_eq!(
            install_plan(FlashAdvice::Install, false, false, true),
            Err(RecoveryRequired)
        );
        assert_eq!(
            install_plan(FlashAdvice::Install, true, false, true),
            Ok([Retry, Restart, ConfirmSupport].as_slice()),
        );
    }
}
