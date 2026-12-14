use super::*;

fn text(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

#[test]
fn the_recipe_of_the_sequencer_call_site_reads_and_writes_back_as_it_is_in_the_port() {
    let t = text(&["jsr 0x400d6982", "jmp 0x400d821e"]);
    let r = recipe_of_text(&t, 6).unwrap();
    assert_eq!(
        r.steps(),
        [TailStep::JsrAbs(0x400d_6982), TailStep::JmpAbs(0x400d_821e)]
    );
    assert_eq!(steps_text(&r), t);
    let c = recipe_of_text(&text(&["copy 2 4", "jsr 0x40000000"]), 0).unwrap();
    assert_eq!(steps_text(&c), text(&["copy 2 4", "jsr 0x40000000"]));
}

#[test]
fn a_step_that_is_not_one_of_the_three_forms_is_refused() {
    for bad in [
        "nop",
        "jsr",
        "jsr 0x1ffffffff",
        "copy 0 300",
        "bra 0x10",
        "copy 0 0",
    ] {
        assert!(recipe_of_text(&text(&[bad]), 0).is_err(), "{bad}");
    }
    assert!(recipe_of_text(&[], 0).is_err());
    assert!(
        recipe_of_text(&text(&["jsr 0x10"]), 13).is_err(),
        "resume behind the end"
    );
}
