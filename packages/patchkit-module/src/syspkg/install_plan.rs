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
    FlashNeeded(FlashNeed),
    AlreadyHealthy,
    RecoveryRequired,
}

impl fmt::Display for InstallRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::FlashNeeded(need) => {
                f.write_str(need.text())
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
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlashAdvice {
    /// The package runs on the core: install it.
    Install,
    /// The core cannot run the package.
    Needed(FlashNeed),
}

/// Why a flash is needed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FlashNeed {
    /// The package or the core does not say enough.
    Unknown,
    /// The flashed part lacks something the package needs.
    Older,
    /// The flashed part's resident table has another, newer major.
    Newer,
}

impl FlashNeed {
    /// The text for the user.
    pub fn text(&self) -> &'static str {
        match self {
            Self::Unknown => {
                "Flash needed. It is not known if this device can run this update. Flash it from the Firmware page."
            }
            Self::Older => {
                "Flash needed. The flashed part on this device is too old for this update. Flash it from the Firmware page."
            }
            Self::Newer => {
                "Flash needed. The flashed part on this device is newer than this update. Flash it from the Firmware page."
            }
        }
    }
}

/// A flashed core as INFO reports it: the packed version (`major << 16 | minor << 8 | patch`) and, from its identity record, the revision
/// and the resident table version. A core without the record reports neither.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Core {
    pub version: u32,
    pub revision: u32,
    pub table: Option<(u16, u16)>,
}

/// The resident table of the released cores that have no identity record and can run a package: the one place where a list is right. A
/// version that is not here (older, or unknown) needs a flash. The oldest core known in use is 0.21.7 of commit f571a1c591, and today's
/// package runs on it (shown on the emulator, docs/design/update-without-flash.md).
const RELEASED_TABLES: [(u32, (u16, u16)); 1] = [(0x00_15_07, (5, 13))];

/// The rule, for the core `core` and what the package needs (`facts`), on `device` (the short name). The table version is decided by the
/// same function as at boot (`dkrt_sdk::table_version::check`); the revision says what the table cannot.
pub fn flash_advice(core: Option<Core>, facts: Option<&PackageFacts>, device: &str) -> FlashAdvice {
    let unknown = FlashAdvice::Needed(FlashNeed::Unknown);
    let (Some(core), Some(facts)) = (core, facts) else {
        return unknown;
    };
    let Some(&revision) = facts.revision.get(device) else {
        return unknown;
    };
    let released = RELEASED_TABLES.iter().find(|(v, _)| *v == core.version);
    let Some(table) = core.table.or(released.map(|(_, t)| *t)) else {
        return FlashAdvice::Needed(FlashNeed::Older);
    };
    if dkrt_sdk::table_version::check(facts.table, table).is_err() {
        let newer = table.0 > facts.table.0;
        FlashAdvice::Needed(if newer {
            FlashNeed::Newer
        } else {
            FlashNeed::Older
        })
    } else if core.revision < revision {
        FlashAdvice::Needed(FlashNeed::Older)
    } else {
        FlashAdvice::Install
    }
}

/// [`flash_advice`] by the facts in the package's envelope (JSON; none for a package without them). `device` is the name INFO reports.
pub fn flash_advice_for(
    facts: Option<&str>,
    device: &str,
    core: Option<Core>,
) -> crate::error::Result<FlashAdvice> {
    let facts: Option<PackageFacts> = facts
        .map(serde_json::from_str)
        .transpose()
        .map_err(|e| crate::error::Error(format!("the system package's flash facts: {e}")))?;
    // INFO's name may carry a suffix (`dt2-...`)
    let short = device.split('-').next().unwrap_or_default().to_ascii_lowercase();
    Ok(flash_advice(core, facts.as_ref(), &short))
}

#[cfg(test)]
mod tests {
    use super::{InstallAction::*, InstallRefusal::*, install_plan};
    use super::{Core, FlashAdvice, FlashNeed, PackageFacts, flash_advice, flash_advice_for};
    use dkrt_abi::resident::{RESIDENT_MAJOR, RESIDENT_MINOR};

    fn facts(table: (u16, u16), revision: u32) -> PackageFacts {
        PackageFacts {
            table,
            revision: [("dt2".to_string(), revision)].into(),
        }
    }

    fn core(table: Option<(u16, u16)>, revision: u32) -> Option<Core> {
        Some(Core {
            version: 0x1508,
            revision,
            table,
        })
    }

    #[test]
    fn a_flash_is_needed_only_when_the_core_cannot_run_the_package() {
        let needs = facts((5, 13), 2);
        let old = FlashAdvice::Needed(FlashNeed::Older);
        for (table, revision, want) in [
            ((5, 13), 2, FlashAdvice::Install),
            ((5, 14), 3, FlashAdvice::Install),
            ((5, 12), 2, old),
            ((4, 13), 2, old),
            ((5, 13), 1, old),
            // a newer core of the same minor version with another table major
            ((6, 0), 2, FlashAdvice::Needed(FlashNeed::Newer)),
        ] {
            let advice = flash_advice(core(Some(table), revision), Some(&needs), "dt2");
            assert_eq!(advice, want, "table {table:?} revision {revision}");
        }
    }

    #[test]
    fn a_core_without_the_record_is_judged_by_the_list_of_releases() {
        let released = |version| {
            let core = Core {
                version,
                revision: 0,
                table: None,
            };
            flash_advice(Some(core), Some(&facts((5, 13), 0)), "dt2")
        };
        assert_eq!(released(0x1507), FlashAdvice::Install);
        assert_eq!(released(0x1506), FlashAdvice::Needed(FlashNeed::Older));
        // and a package that needs a newer revision refuses it
        let core = Core {
            version: 0x1507,
            revision: 0,
            table: None,
        };
        assert_eq!(
            flash_advice(Some(core), Some(&facts((5, 13), 1)), "dt2"),
            FlashAdvice::Needed(FlashNeed::Older)
        );
    }

    /// The owner's Digitakt II runs the core of f571a1c591: 0.21.7, no identity record. A later commit of the same version changed the
    /// service ABI the core reports (ef3aadb645, the package's side of the boundary only), so two cores of one number differ; the rule
    /// does not read that word, and today's package and services run on the older one.
    #[test]
    fn the_core_of_f571a1c591_installs_todays_package_without_a_flash() {
        let in_use = Core {
            version: 0x1507,
            revision: 0,
            table: None,
        };
        let today = facts((RESIDENT_MAJOR, RESIDENT_MINOR), 0);
        assert_eq!(
            flash_advice(Some(in_use), Some(&today), "dt2"),
            FlashAdvice::Install
        );
    }

    #[test]
    fn the_package_decides_by_its_own_facts_and_without_them_needs_a_flash() {
        let core = core(Some((5, 13)), 0);
        // facts that this build has never seen
        let json = r#"{"table":[5,99],"revision":{"dt2":0}}"#;
        let advice = |facts, device| flash_advice_for(facts, device, core).unwrap();
        assert_eq!(
            advice(Some(json), "dt2"),
            FlashAdvice::Needed(FlashNeed::Older)
        );
        let unknown = FlashAdvice::Needed(FlashNeed::Unknown);
        assert_eq!(advice(None, "dt2"), unknown);
        assert_eq!(advice(Some(json), "dn2"), unknown);
        let need = FlashAdvice::Needed(FlashNeed::Older);
        assert_eq!(
            install_plan(need, false, true, false),
            Err(FlashNeeded(FlashNeed::Older))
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
