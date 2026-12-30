use super::*;
use crate::check_selection;

/// The two devices: (voices, headroom, terms), with the terms of `devices/cycle-factors.json`.
const DN2: (u32, u32, VoiceTerms) = (16, 92_796, VoiceTerms::new(1287, 8471));
const DT2: (u32, u32, VoiceTerms) = (16, 194_244, VoiceTerms::new(1139, 0));

#[test]
fn the_selection_rule_over_a_table() {
    // (device, machines, effects, the load)
    let table: &[((u32, u32, VoiceTerms), &[u32], &[u32], u32)] = &[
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
fn the_ceiling_is_the_dearest_voice_that_still_fits() {
    for (voices, headroom, terms) in [DN2, DT2, (16, 1000, VoiceTerms::NONE)] {
        let top = terms.ceiling(voices, headroom);
        assert!(terms.load(voices, top) <= headroom);
        assert!(terms.load(voices, top + 1) > headroom);
    }
}

#[test]
fn the_terms_are_read_from_the_profile_values() {
    let mut limits = [
        (dkheader::name_hash(ADAPTER_KEY), 7),
        (dkheader::name_hash(REPLACED_KEY), 9),
    ];
    limits.sort();
    assert_eq!(VoiceTerms::of_profile(&limits), VoiceTerms::new(7, 9));
    assert_eq!(VoiceTerms::of_profile(&[]), VoiceTerms::NONE);
}
