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
mod tests;
