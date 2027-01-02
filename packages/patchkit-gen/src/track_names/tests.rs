use super::*;

fn facts(word: &str, count: u8) -> TrackFacts {
    let text = format!(
        "[[track]]\nkind = \"digital\"\ncount = {count}\nname = \"{word} {{n}}\"\n\
         [[track]]\nkind = \"fx\"\nname = \"FX\"\nwrites = true\n"
    );
    TrackFacts::read("x", &text, false).unwrap()
}

#[test]
fn devices_that_name_a_track_differently_are_refused() {
    let (a, b) = (facts("Track", 16), facts("Voice", 16));
    assert!(files([("a", &a), ("b", &b)]).is_err());
}

#[test]
fn a_written_fx_track_at_the_number_of_another_devices_track_is_refused() {
    let (a, b) = (facts("Track", 16), facts("Track", 8));
    assert!(files([("a", &a), ("b", &b)]).is_err());
}
