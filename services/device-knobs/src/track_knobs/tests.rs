use super::*;

const FACTS: KnobFacts = KnobFacts {
    machine_owners: 7,
    filter_owner_first: Some(7),
    filter_types: 6,
    common: &[13, 17],
};

fn row(owner: u32) -> StockRow {
    let mut row = [0; 13];
    row[0] = owner;
    row
}

#[test]
fn a_track_has_the_knobs_of_its_machine_its_filter_type_and_the_common_ones() {
    let track = TrackKnobs {
        machine: 2,
        filter: Some(3),
    };
    for (owner, has) in [
        (2, true),
        (3, false),
        (10, true),
        (7, false),
        (13, true),
        (17, true),
        (16, false),
        (u32::MAX, false),
    ] {
        assert_eq!(track.admits(&FACTS, &row(owner)), has, "owner {owner}");
    }
}

#[test]
fn a_machine_of_a_module_has_no_stock_machine_knobs() {
    let track = TrackKnobs {
        machine: 16,
        filter: Some(0),
    };
    assert!((0..7).all(|owner| !track.admits(&FACTS, &row(owner))));
    assert!(track.admits(&FACTS, &row(7)));
}

#[test]
fn the_owners_of_a_sound_are_its_machines_filters_and_common_ones() {
    assert!([0, 6, 7, 12, 13, 17].iter().all(|&o| FACTS.sound(o)));
    assert!(![14, 18, 53, u32::MAX].iter().any(|&o| FACTS.sound(o)));
}
