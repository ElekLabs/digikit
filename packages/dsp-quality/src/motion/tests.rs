use std::f64::consts::TAU;

use super::{
    course::{BLOCK, Course, Motion},
    order::{examples, grouped},
    path::ParameterPath,
    row::{Row, Verdict, of_channels},
    run::{Plan, run},
};
use crate::{
    measure::{Fault, MotionFaults},
    subject::{Drive, Kind, Knob, Stimulus, Subject},
};

fn knob(name: &str) -> Knob {
    Knob {
        name: name.into(),
        lo: 0.0,
        hi: 32_512.0,
        default: 0.0,
        grid: 256.0,
        stepped: false,
    }
}

#[test]
fn every_rest_of_a_course_is_at_one_position_and_clear_of_the_motions() {
    for course in [Course::continuous(true), Course::stepped()] {
        for rest in &course.rest {
            let held = &course.positions[rest.start / BLOCK..rest.end / BLOCK];
            assert!(held.iter().all(|&p| p == held[0]), "{rest:?}");
            for (_, motion) in &course.motions {
                assert!(rest.end <= motion.start || motion.end <= rest.start);
            }
        }
    }
}

#[test]
fn a_course_sweeps_jumps_and_wiggles() {
    let kinds: Vec<Motion> = Course::continuous(true)
        .motions
        .iter()
        .map(|m| m.0)
        .collect();
    assert_eq!(
        kinds,
        [Motion::Sweep, Motion::Jump, Motion::Jump, Motion::Wiggle]
    );
    assert_eq!(Course::stepped().motions.len(), 2);
}

#[test]
fn the_device_path_smooths_a_machine_word_and_samples_an_effect_knob() {
    let k = knob("k");
    let mut set = vec![0.0; 400];
    set[100..].fill(32_512.0);
    let machine = ParameterPath::Device.dsp_values(Kind::Machine, &k, &set);
    // 22 ms is 33 blocks: 63 percent of the way
    let way = machine[132] / 32_512.0;
    assert!((0.6..0.67).contains(&way), "{way}");
    assert!(machine[399] >= 32_511.0 - 256.0, "{}", machine[399]);
    let mut set = vec![0.0; 200];
    set[60..].fill(1.0);
    let effect = ParameterPath::Device.dsp_values(Kind::Effect, &k, &set);
    assert_eq!((effect[99], effect[100]), (0.0, 1.0));
    assert_eq!(ParameterPath::Raw.dsp_values(Kind::Machine, &k, &set), set);
}

fn row(module: &str, knob: &str, click: f64, rest: f64) -> Row {
    let fault = |moving_db, rest_db| Fault { moving_db, rest_db };
    Row {
        module: module.into(),
        device: "d".into(),
        knob: knob.into(),
        knob_index: 0,
        stepped: false,
        pitch: false,
        stimulus: "s".into(),
        stimulus_index: 0,
        struck: false,
        motion: "slow sweep",
        kind: Motion::Sweep,
        faults: Some(MotionFaults {
            click: fault(click, rest),
            zipper: fault(-90.0, -90.0),
            dip_db: Some(0.0),
        }),
        change_db: Some(0.0),
        refused: None,
        channel: 0,
    }
}

#[test]
fn severity_is_the_level_of_what_the_movement_adds() {
    assert_eq!(row("m", "a", -20.0, -60.0).severity(), -20.0);
    assert!(row("m", "a", -20.0, -21.0).severity() < -80.0);
    let mut silent = row("m", "a", -20.0, -60.0);
    silent.change_db = Some(-100.0);
    assert!(!silent.likely() && silent.unjudged().is_some());
    let mut dropout = row("m", "a", -90.0, -90.0);
    dropout.faults = dropout.faults.map(|f| MotionFaults {
        dip_db: Some(-40.0),
        ..f
    });
    assert!(dropout.likely() && dropout.severity() == -20.0);
    // a struck sound ends on its own, and a pitch knob asks for what the measures see
    dropout.struck = true;
    assert!(!dropout.likely());
    assert!(!row("m", "noise", -2.0, -16.0).likely());
    let mut pitch = row("m", "tune", -20.0, -60.0);
    pitch.pitch = true;
    assert!(!pitch.likely());
}

#[test]
fn grouped_keeps_the_worst_row_of_each_knob_and_motion() {
    let rows = [
        row("m", "a", -40.0, -60.0),
        row("m", "a", -10.0, -60.0),
        row("m", "b", -5.0, -60.0),
        row("m", "c", -30.0, -31.0),
    ];
    let found: Vec<(&str, f64)> = grouped(rows.iter())
        .iter()
        .map(|r| (r.knob.as_str(), r.faults.unwrap().click.moving_db))
        .collect();
    assert_eq!(found, [("b", -5.0), ("a", -10.0), ("c", -30.0)]);
}

#[test]
fn the_examples_are_the_likely_faults_of_different_knobs() {
    let rows = [
        row("m", "a", -40.0, -60.0),
        row("m", "a", -10.0, -60.0),
        row("m", "b", -45.0, -60.0),
        row("m", "c", -30.0, -31.0),
    ];
    let found: Vec<&str> = examples(&rows, 5).iter().map(|r| r.knob.as_str()).collect();
    assert_eq!(found, ["a", "b"]);
    assert_eq!(examples(&rows, 1).len(), 1);
}

/// A stereo sine whose right channel follows the "gain" knob in steps of a block; the other knob does nothing.
struct Fake(Vec<Knob>);

impl Subject for Fake {
    fn kind(&self) -> Kind {
        Kind::Effect
    }

    fn knobs(&self) -> &[Knob] {
        &self.0
    }

    fn stimuli(&self) -> &[Stimulus] {
        &[Stimulus::Chord]
    }

    fn render(&self, _: Stimulus, drive: &Drive) -> Result<Vec<Vec<f32>>, String> {
        let mut gain = 0.0;
        let (mut left, mut right) = (Vec::new(), Vec::new());
        for k in 0..drive.blocks {
            if let Some((0, value)) = drive.change(k) {
                gain = value / self.0[0].hi;
            }
            for i in 0..BLOCK {
                let tone = (TAU * 220.0 * (k * BLOCK + i) as f64 / 48_000.0).sin();
                left.push((0.2 * tone) as f32);
                right.push(((0.2 + 0.2 * gain) * tone) as f32);
            }
        }
        Ok(vec![left, right])
    }
}

#[test]
fn rows_judge_every_knob_on_every_channel() {
    let fake = Fake(vec![knob("gain"), knob("nothing")]);
    let plan = Plan {
        module: "m",
        device: "d",
        path: ParameterPath::Raw,
        quick: false,
        threads: 2,
    };
    let rows = run(&fake, &plan).unwrap();
    let of = |name: &str, kind: Motion| {
        rows.iter()
            .find(|r| r.knob == name && r.kind == kind)
            .unwrap()
    };
    // the jump is on the right channel only
    let jump = of("gain", Motion::Jump);
    assert!(jump.click(), "{:?}", jump.faults);
    assert_eq!(jump.channel, 1);
    assert_eq!(
        of("nothing", Motion::Jump).unjudged(),
        Some("no effect on this sound")
    );
}

#[test]
fn a_measure_that_could_not_judge_a_row_does_not_call_it_clean() {
    let mut pitch = row("m", "tune", -20.0, -60.0);
    pitch.pitch = true;
    assert_eq!(pitch.click_verdict(), Verdict::Unjudged);
    let noisy = row("m", "noise", -2.0, -16.0);
    assert_eq!(noisy.click_verdict(), Verdict::Unjudged);
    assert_eq!(noisy.zipper_verdict(), Verdict::Clean);
    let mut struck = row("m", "a", -90.0, -90.0);
    struck.struck = true;
    assert_eq!(struck.dropout_verdict(), Verdict::Unjudged);
    struck.struck = false;
    assert_eq!(struck.dropout_verdict(), Verdict::Clean);
}

#[test]
fn the_channel_shown_is_the_one_with_the_fault() {
    let clean = row("m", "a", -90.0, -90.0).faults.unwrap();
    let dropout = MotionFaults {
        dip_db: Some(-40.0),
        ..clean
    };
    let zipper = MotionFaults {
        zipper: Fault {
            moving_db: -30.0,
            rest_db: -90.0,
        },
        ..clean
    };
    for faulty in [dropout, zipper] {
        assert_eq!(of_channels(&[Some(clean), Some(faulty)]).1, 1);
        assert_eq!(of_channels(&[Some(faulty), Some(clean)]).1, 0);
    }
    // a louder channel whose rests hide faults does not hide the fault of the other one
    let hidden = row("m", "a", -5.0, -12.0).faults.unwrap();
    let click = row("m", "a", -30.0, -90.0).faults.unwrap();
    let (merged, shown) = of_channels(&[Some(hidden), Some(click)]);
    assert_eq!((merged.unwrap().click.moving_db, shown), (-30.0, 1));
}
