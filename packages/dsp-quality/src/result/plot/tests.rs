use super::*;
use crate::motion::Recording;

fn labels(input: Option<Vec<f32>>) -> Vec<(String, Option<String>)> {
    let signal = vec![0.1_f32; 64];
    let take = Take {
        recording: Recording {
            channels: vec![signal.clone()],
            positions: vec![0.0, 1.0],
            rests: Vec::new(),
            motions: Vec::new(),
            onsets: Vec::new(),
        },
        still: vec![signal.clone()],
        residuals: vec![signal],
        input,
    };
    players(&take, 0, &(0..64))
        .into_iter()
        .map(|player| (player.label, player.note))
        .collect()
}

#[test]
fn an_effect_plays_its_input_and_a_machine_has_no_source() {
    let named = |name: &str| (name.to_string(), None);
    let residual = ("Residual".to_string(), Some("+20 dB".to_string()));
    assert_eq!(
        labels(Some(vec![0.2; 64])),
        [named("Source"), named("Output"), residual.clone()]
    );
    assert_eq!(labels(None), [named("Output"), residual]);
}
