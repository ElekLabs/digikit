use super::*;

fn facts(word: &str, count: u8, writes: bool) -> TrackFacts {
    let text = format!(
        "[[track]]\nkind = \"digital\"\ncount = {count}\nname = \"{word} {{n}}\"\n\
         [[track]]\nkind = \"fx\"\nname = \"FX\"\nwrites = {writes}\n"
    );
    TrackFacts::read("x", &text, false).unwrap()
}

#[test]
fn devices_that_name_a_track_differently_are_refused() {
    let (a, b) = (facts("Track", 16, true), facts("Voice", 16, true));
    assert!(names([("a", &a), ("b", &b)]).is_err());
}

#[test]
fn each_device_has_its_own_fx_number_also_when_digikit_does_not_write_it() {
    let (a, b) = (facts("Track", 16, true), facts("Track", 12, false));
    let cases = names([("a", &a), ("b", &b)]).unwrap().cases;
    assert_eq!(cases[&(16, 12)], "Track 13");
    assert_eq!(cases[&(12, 12)], "FX");
}
