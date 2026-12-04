//! The version rules of services: a service meets a binding or query by [`version_satisfies`] (Cargo-style: below 1.0 the same minor and a patch not older, from 1.0 the same major
//! and not older); the needs of packages have their own, older rules ([`provider_meets`], [`core_meets`]).
//!
//! Versions are packed `major << 16 | minor << 8 | patch` (`dkheader::Need::min_version`, a provider's PROVIDES item). The loader applies the rule to
//! `[[service_import]]` bindings and resident queries; the package graph applies [`provider_meets`] and [`core_meets`] to the needs. This is the one copy.

/// True when a provider of `provided` meets a need of at least `minimum`, the one rule of a service need (docs/plans/sdk-versioning-by-service.md section 4).
/// In 0.x a minor may break: the minor must equal the need's and the patch be at least the need's. From 1.0 a minor only adds: the same major, `provided >= minimum`.
#[inline(always)]
pub const fn version_satisfies(provided: u32, minimum: u32) -> bool {
    if minimum >> 16 == 0 {
        provided >> 8 == minimum >> 8 && provided & 255 >= minimum & 255
    } else {
        provided >= minimum && provided >> 16 == minimum >> 16
    }
}

/// True when a service of a package at `provided` meets a need of at least `minimum`: a minimum of 0 is any version, any other is met by [`version_satisfies`]. The
/// minimum of a need is on the service's own scale (the `since` of the service imports it links, `dkheader::Need::min_version`).
#[inline(always)]
pub const fn provider_meets(provided: u32, minimum: u32) -> bool {
    minimum == 0 || version_satisfies(provided, minimum)
}

/// True when an API of the core at `provided` meets a need of at least `minimum`: a need names a runtime version, so only a newer minimum refuses.
#[inline(always)]
pub const fn core_meets(provided: u32, minimum: u32) -> bool {
    minimum <= provided
}

#[cfg(test)]
mod tests {
    use super::*;

    /// (provided, minimum, accepted): in 0.x the minor must be equal and the patch not older, from 1.0 the major equal and not older.
    #[test]
    fn a_service_need_is_met_by_the_rule_of_its_scale() {
        const TABLE: [(u32, u32, bool); 11] = [
            (0x000803, 0x000800, true),
            (0x000800, 0x000800, true),
            (0x000900, 0x000800, false),
            (0x000800, 0x000803, false),
            (0x000700, 0x000800, false),
            (0x010200, 0x010000, true),
            (0x010200, 0x010200, true),
            (0x010100, 0x010200, false),
            (0x020000, 0x010000, false),
            (0x000900, 0x010000, false),
            (0x010000, 0x000800, false),
        ];
        for (provided, minimum, accepted) in TABLE {
            assert_eq!(
                version_satisfies(provided, minimum),
                accepted,
                "{provided:#08x} against {minimum:#08x}"
            );
        }
    }

    #[test]
    fn a_need_of_zero_is_any_version_and_any_other_is_met_by_the_service_rule() {
        assert!(provider_meets(0x010200, 0x010100));
        assert!(!provider_meets(0x020000, 0x010100));
        assert!(!provider_meets(0x010000, 0x010100));
        assert!(provider_meets(0x000803, 0x000800));
        assert!(!provider_meets(0x000900, 0x000800));
        assert!(provider_meets(0x010200, 0));
        assert!(provider_meets(0x000100, 0));
    }

    #[test]
    fn only_a_newer_minimum_than_the_core_refuses() {
        assert!(core_meets(0x000900, 0));
        assert!(core_meets(0x000900, 0x000700));
        assert!(core_meets(0x000900, 0x000900));
        assert!(!core_meets(0x000900, 0x000901));
        assert!(
            core_meets(0x010000, 0x000900),
            "a core of another major still meets an older floor"
        );
    }
}
