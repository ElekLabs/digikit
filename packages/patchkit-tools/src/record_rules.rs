//! The rule for the records of a built module: for each record kind, the validator of the service that owns the kind.
//!
//! `dkheader::KINDS` names the owner of each kind (`[[service.record]]` of the service manifests). The services are Rust crates and the map from an owner's name to its crate is generated
//! from the manifests (`dk-service-rules`, `patchkit gen`); `patchkit-tools catalog-check` fails for an owner without a rule. The rule of a service is the free `validate` of its `records.rs` (`dkrt_svc_lfo::records::validate`), which is the function the
//! service's `Records::validate` runs, so patchkit needs no core and no host fake to call it.
//!
//! What the validators cover is what the records' own bytes decide: each service's `validate` module names its checks. What needs the device, the module's image, another record kind or the registry
//! state stays in the service's `check` at load, so a module that passes here can still be refused at load for those. Not for wasm32: the services are host and ColdFire crates.
use dkrt_abi::service::Problem;

type Rule = dk_service_rules::Rule;

/// The rule of the service `owner`: the rules crate's, which `patchkit gen` writes from the manifests.
fn owner_rule(owner: &str) -> Option<Rule> {
    dk_service_rules::rule(owner)
}

/// The record kinds whose owner has no rule, as `(kind, owner)`: empty when each owner has a rule.
pub fn unruled_kinds() -> Vec<(u32, &'static str)> {
    dkheader::KINDS
        .iter()
        .filter(|(_, _, owner)| owner_rule(owner).is_none())
        .map(|(kind, _, owner)| (*kind, *owner))
        .collect()
}

/// The name of the service with the hash `service` that owns the local record kind `kind`.
pub fn owner_of(service: u32, kind: u32) -> Option<&'static str> {
    dkheader::KINDS
        .iter()
        .find(|k| k.0 == kind && dkheader::name_hash(k.2) == service)
        .map(|k| k.2)
}

/// Runs the owner's rule over the bodies of one kind (in file order). A kind no service owns, or an owner with no entry here, is a problem of its own.
pub fn validate(service: u32, kind: u32, bodies: &[&[u8]]) -> Vec<Problem> {
    let mut out = vec![];
    match owner_of(service, kind).and_then(owner_rule) {
        Some(rule) => rule(kind, bodies, &mut |p| out.push(p)),
        None => out.push(Problem::set(
            kind,
            dkrt_sdk::E_FORMAT,
            "no service owns this record kind",
        )),
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_owner_of_a_kind_judges_its_records() {
        // an lfo_shape set of no records is refused by the lfo service, a machines kind set of none is accepted
        assert_eq!(
            validate(dkheader::SERVICE_LFO_SHAPE, dkheader::KIND_LFO_SHAPE, &[]).len(),
            1
        );
        assert!(validate(dkheader::SERVICE_PARAM, dkheader::KIND_PARAM, &[]).is_empty());
        assert_eq!(validate(dkheader::SERVICE_LFO_SHAPE, 999, &[]).len(), 1);
        // the same local number is another kind of another service: kind 1 of `lfo` is not a kind of `machines`' owner rule
        assert_eq!(
            validate(dkheader::SERVICE_EFFECT, dkheader::KIND_LFO_SHAPE, &[]).len(),
            0
        );
    }
}
