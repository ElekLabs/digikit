use super::*;
use crate::check_selection;

/// A device as the rule sees it: (voices, headroom, terms).
type Dev = (u32, u32, VoiceTerms);

/// The two devices, with the terms of `devices/cycle-factors.json`.
const DN2: Dev = (16, 92_796, VoiceTerms::new(1287, 8471));
const DT2: Dev = (16, 194_244, VoiceTerms::new(1139, 0));

#[test]
fn the_selection_rule_over_a_table() {
    // (device, machines, effects, the load)
    let table: &[(Dev, &[u32], &[u32], u32)] = &[
        // no machine: the effects only, whatever the terms
        (DN2, &[], &[], 0),
        (DN2, &[], &[6958, 12506], 19464),
        (DT2, &[], &[6958], 6958),
        // ours cheaper than the replaced voice: nothing, never a credit for the effects
        (DN2, &[2646], &[], 0),
        (DN2, &[5684], &[19464], 19464),
        // equal: still nothing
        (DN2, &[8471 - 1287], &[5], 5),
        // dearer: what is above the replaced voice, for every voice
        (DN2, &[10_000], &[], 16 * (10_000 + 1287 - 8471)),
        // several machines: the largest counts
        (DN2, &[2646, 10_000, 5684], &[100], 16 * 2816 + 100),
        (DT2, &[2609, 5516], &[100], 16 * (5516 + 1139) + 100),
    ];
    for &((voices, headroom, terms), machines, fx, load) in table {
        let c = check_selection(voices, headroom, terms, machines, fx);
        assert_eq!(c.own, load, "{voices} {terms:?} {machines:?} {fx:?}");
        assert_eq!(c.fits, load <= headroom);
    }
}

#[test]
fn the_ceiling_is_the_dearest_machine_that_still_fits() {
    for (voices, headroom, terms) in [DN2, DT2, (16, 1000, VoiceTerms::NONE)] {
        let top = terms.ceiling(voices, headroom);
        assert!(terms.claim(top) * voices <= headroom);
        assert!(terms.claim(top + 1) * voices > headroom);
    }
}

#[test]
fn the_terms_are_read_from_the_profile_values() {
    let limits = [(OFFSET_KEY, -7184i32 as u32)];
    assert_eq!(VoiceTerms::of_profile(&limits), VoiceTerms::new(0, 7184));
    assert_eq!(VoiceTerms::of_profile(&[]), VoiceTerms::NONE);
}

#[test]
fn the_offset_says_all_the_claim_uses() {
    for (_, _, terms) in [DN2, DT2] {
        for cost in [0, 1, 2646, 8471 - 1287, 20_000] {
            assert_eq!(
                VoiceTerms::of_offset(terms.offset()).claim(cost),
                terms.claim(cost)
            );
        }
    }
}
