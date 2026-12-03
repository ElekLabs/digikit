//! Why a live load or reload was refused, in the one word the `LIFECYCLE` events of the live job carry as `detail` (docs/INSTRUMENTATION.md "Lifecycle events").
//!
//! The word is `rule << 24 | package << 16 | arg`: `rule` is one of the `RULE_*` numbers, `package` the record the rule is about (for a need rule the package that has the need; for a pool
//! the record that owns the pool, `0xff` for the core), `arg` the low 16 bits of a name hash (the needed service, or the pool) or a status. Zero is "no detail".
use dkrt_abi::package::PackageId;

/// A need that nothing on the card or in the live set provides; `arg`: the service name hash.
pub const RULE_NEED_UNMET: u8 = 1;
/// A need that a provider meets only at another major version; `arg`: the service name hash.
pub const RULE_NEED_VERSION: u8 = 2;
/// Packages that need each other; `package` is on the cycle.
pub const RULE_NEED_CYCLE: u8 = 3;
/// A provider of the needed service is on the card and the boot refused it, so it is not offered; `arg`: the service name hash.
pub const RULE_PROVIDER_REFUSED: u8 = 4;
/// A pool is short; `package`: the pool's owner, `arg`: the pool's name hash.
pub const RULE_POOL_SHORT: u8 = 5;
/// The card was busy while the providers were looked for; the job asks again.
pub const RULE_STORE_BUSY: u8 = 6;
/// The file is refused by the rules of the core (owners, keys, capacity); `arg`: the status.
pub const RULE_ADMISSION: u8 = 7;
/// The load would bring up a service that belongs to the boot's set (the settings overlay).
pub const RULE_BOOT_ONLY: u8 = 8;
/// The file itself did not pass its checks; `arg`: the status.
pub const RULE_FILE: u8 = 9;
/// A service this package needs was refused when it was tried; `package`: that service.
pub const RULE_NEED_REFUSED: u8 = 10;
/// The entries of the file's DSP section have no owner: no service that owns them is up, and none on the card is needed by the file.
pub const RULE_DSP_OWNER: u8 = 12;
/// Another refusal of the manager; `arg`: the status.
pub const RULE_OTHER: u8 = 11;

/// The word of a refusal: its rule and what the rule is about.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RefusalDetail(u32);

impl RefusalDetail {
    /// No detail.
    pub const NONE: RefusalDetail = RefusalDetail(0);

    /// The refusal `rule` about `package`, with `arg` (a name hash or a status; its low 16 bits are kept).
    pub const fn new(rule: u8, package: u8, arg: u32) -> RefusalDetail {
        RefusalDetail((rule as u32) << 24 | (package as u32) << 16 | (arg & 0xffff))
    }

    /// The refusal `rule` about `package` for the service `service` (a name hash).
    pub const fn need(rule: u8, package: PackageId, service: u32) -> RefusalDetail {
        RefusalDetail::new(rule, package.0, service)
    }

    /// The word the event carries.
    pub const fn word(self) -> u32 {
        self.0
    }

    /// The rule number.
    pub const fn rule(self) -> u8 {
        (self.0 >> 24) as u8
    }

    /// The record the rule is about.
    pub const fn package(self) -> u8 {
        (self.0 >> 16) as u8
    }

    /// The name hash (low 16 bits) or status.
    pub const fn arg(self) -> u32 {
        self.0 & 0xffff
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_word_keeps_rule_package_and_the_low_half_of_the_argument() {
        let d = RefusalDetail::new(RULE_NEED_UNMET, 3, 0xabcd_1234);
        assert_eq!(d.word(), 0x0103_1234);
        assert_eq!(
            (d.rule(), d.package(), d.arg()),
            (RULE_NEED_UNMET, 3, 0x1234)
        );
        assert_eq!(RefusalDetail::NONE.word(), 0);
    }
}
