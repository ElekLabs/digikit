use super::BeforeNote;

fn before(step: usize, value: f32) -> BeforeNote {
    BeforeNote {
        step,
        at: 4,
        heard: vec![[value; 64]],
    }
}

#[test]
fn a_block_before_a_note_is_silent_or_the_rest_of_the_note_before() {
    let fault = |step, heard: f32, refill, rest: Option<f32>| {
        let rest = rest.map(|x| vec![[x; 64]]);
        before(step, heard).fault(&before(step, refill), rest.as_deref())
    };
    let at = |why| Some(format!("the block before the note at block 4: it {why}"));
    assert_eq!(fault(0, 0.0, 0.0, None), None);
    assert_eq!(fault(1, 0.0, 0.0, None), None);
    assert_eq!(fault(1, 0.25, 0.25, Some(0.25)), None);
    assert_eq!(fault(0, 0.25, 0.25, None), at("is not silent"));
    assert_eq!(
        fault(1, 0.5, 0.5, Some(0.25)),
        at("is neither silent nor the rest of the note before")
    );
    assert_eq!(
        fault(0, 0.0, 0.5, None),
        at("depends on what was in memory before the note")
    );
}
