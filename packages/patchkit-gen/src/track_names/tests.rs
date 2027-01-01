use super::*;

fn facts(word: &str) -> TrackFacts {
    let text = format!(
        "[[track]]\nkind = \"digital\"\ncount = 16\nname = \"{word} {{n}}\"\n\
         [[track]]\nkind = \"fx\"\nname = \"FX\"\nwrites = true\n"
    );
    TrackFacts::read("x", &text).unwrap()
}

#[test]
fn devices_that_name_a_track_differently_are_refused() {
    let (a, b) = (facts("Track"), facts("Voice"));
    assert!(files([("a", &a), ("b", &b)]).is_err());
}
