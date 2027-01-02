use std::f64::consts::TAU;

use super::{
    course::{BLOCK, Course, Motion},
    path::ParameterPath,
    row::{Row, of_channels},
    run::{Plan, run, take},
};
use crate::{
    control::Control,
    measure::{Fault, MotionFaults},
    plan::{MoveCase, Segment, Sound},
    result::{State, of_row},
    subject::{Drive, Kind, Knob, Stimulus, Subject},
};

static CONTROL: Control = Control::new();

/// A course with each kind of movement, on the times of the baseline.
pub(crate) fn segments(wiggle: bool) -> Vec<Segment> {
    use Segment::{Hold, Jump, Rest, Sweep, Wiggle};
    let hold = |at, seconds| Hold { at, seconds };
    let rest = |seconds| Rest { seconds };
    let jump = |from, to| {
        [
            hold(from, 0.062),
            Jump {
                from,
                to,
                settle: 0.25,
            },
            rest(0.438),
        ]
    };
    let mut out = vec![hold(0.0, 0.25), rest(0.5)];
    out.push(Sweep {
        from: 0.0,
        to: 1.0,
        seconds: 2.0,
        settle: 0.25,
    });
    out.push(rest(0.5));
    out.extend(jump(1.0, 0.0));
    out.extend(jump(0.0, 1.0));
    out.extend([hold(1.0, 0.062), hold(0.5, 0.25), rest(0.438)]);
    if wiggle {
        out.push(Wiggle {
            hz: 8.0,
            seconds: 1.0,
            settle: 0.25,
        });
        out.push(rest(0.5));
    }
    out
}

pub(super) fn continuous(wiggle: bool) -> Course {
    Course::of(&segments(wiggle)).unwrap()
}

pub(crate) fn knob(name: &str) -> Knob {
    Knob {
        name: name.into(),
        short: None,
        lo: 0.0,
        hi: 32_512.0,
        default: 0.0,
        grid: 256.0,
        stepped: false,
        unit: 1.0,
        stock_tune: false,
    }
}

#[test]
fn every_rest_of_a_course_is_at_one_position_and_clear_of_the_motions() {
    let stepped = [
        segments(false)[..2].to_vec(),
        segments(false)[4..10].to_vec(),
    ]
    .concat();
    for course in [continuous(true), Course::of(&stepped).unwrap()] {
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
    let kinds: Vec<Motion> = continuous(true).motions.iter().map(|m| m.0).collect();
    assert_eq!(
        kinds,
        [Motion::Sweep, Motion::Jump, Motion::Jump, Motion::Wiggle]
    );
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
        case_index: 0,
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
fn a_knob_with_no_effect_on_a_sound_is_not_judged() {
    let mut silent = row("m", "a", -20.0, -60.0);
    silent.change_db = Some(-100.0);
    assert!(silent.measured().is_none() && silent.unjudged().is_some());
}

/// A stereo sine whose right channel follows the "gain" knob in steps of a block; the other knob does nothing.
pub(crate) struct Fake(pub(crate) Vec<Knob>);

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
    let moves: Vec<MoveCase> = ["gain", "nothing"]
        .into_iter()
        .map(|parameter| MoveCase {
            parameter: parameter.into(),
            play: vec![Sound::Chord],
            values: Vec::new(),
            course: segments(true),
            retrigger: 0.25,
            expect: Vec::new(),
        })
        .collect();
    let plan = Plan {
        module: "m",
        device: "d",
        path: ParameterPath::Raw,
        moves: &moves,
        threads: 2,
        control: &CONTROL,
    };
    let rows = run(&fake, &plan).unwrap();
    let of = |name: &str, kind: Motion| {
        rows.iter()
            .find(|r| r.knob == name && r.kind == kind)
            .unwrap()
    };
    // the jump is on the right channel only
    let jump = of("gain", Motion::Jump);
    assert!(jump.faults.unwrap().click.added(), "{:?}", jump.faults);
    assert_eq!(jump.channel, 1);
    assert_eq!(
        of("nothing", Motion::Jump).unjudged(),
        Some("no effect on this sound")
    );
}

#[test]
fn a_take_is_rendered_again_from_its_own_case() {
    let fake = Fake(vec![knob("gain"), knob("nothing")]);
    // two cases of one knob: the second moves it back and forth
    let case = |wiggle| MoveCase {
        parameter: "gain".into(),
        play: vec![Sound::Chord],
        values: vec![0.0, 256.0],
        course: segments(wiggle),
        retrigger: 0.25,
        expect: Vec::new(),
    };
    let moves = [case(false), case(true)];
    let plan = Plan {
        module: "m",
        device: "d",
        path: ParameterPath::Raw,
        moves: &moves,
        threads: 1,
        control: &CONTROL,
    };
    let rows = run(&fake, &plan).unwrap();
    let wiggle = rows.iter().find(|r| r.kind == Motion::Wiggle).unwrap();
    let again = take(&fake, &plan, wiggle).unwrap();
    assert_eq!(
        again.recording.channels[0].len(),
        Course::of(&moves[1].course).unwrap().blocks() * BLOCK
    );
}

/// A `Fake` that keeps the settings of every render.
struct Heard(Fake, std::sync::Mutex<Vec<Vec<f64>>>);

impl Subject for Heard {
    fn kind(&self) -> Kind {
        self.0.kind()
    }

    fn knobs(&self) -> &[Knob] {
        self.0.knobs()
    }

    fn stimuli(&self) -> &[Stimulus] {
        self.0.stimuli()
    }

    fn render(&self, stimulus: Stimulus, drive: &Drive) -> Result<Vec<Vec<f32>>, String> {
        self.1.lock().unwrap().push(drive.settings.to_vec());
        self.0.render(stimulus, drive)
    }
}

#[test]
fn the_fixed_values_of_a_case_reach_the_subject_as_words() {
    let of_a_machine = |name| Knob {
        unit: 256.0,
        ..knob(name)
    };
    let heard = Heard(
        Fake(vec![of_a_machine("gain"), of_a_machine("play")]),
        Default::default(),
    );
    let moves = [MoveCase {
        parameter: "gain".into(),
        play: vec![Sound::Chord],
        values: vec![0.0, 7.0],
        course: segments(false),
        retrigger: 0.25,
        expect: Vec::new(),
    }];
    let plan = Plan {
        module: "m",
        device: "d",
        path: ParameterPath::Raw,
        moves: &moves,
        threads: 1,
        control: &CONTROL,
    };
    run(&heard, &plan).unwrap();
    let heard = heard.1.into_inner().unwrap();
    assert!(!heard.is_empty() && heard.iter().all(|s| s == &[0.0, 1792.0]));
}

#[test]
fn a_value_that_the_sound_hides_is_not_measured_and_a_pitch_knob_has_none() {
    let states = |row: &Row| of_row(row).map(|m| m.state);
    use State::{Measured, NotMeasured, Pitch, Unchanged};
    let mut pitch = row("m", "tune", -20.0, -60.0);
    pitch.pitch = true;
    assert_eq!(states(&pitch), [Measured, Pitch, Pitch]);
    let noisy = row("m", "noise", -2.0, -16.0);
    assert_eq!(states(&noisy), [Measured, NotMeasured, Unchanged]);
    let mut struck = row("m", "a", -90.0, -90.0);
    struck.struck = true;
    assert_eq!(states(&struck), [NotMeasured, Unchanged, Unchanged]);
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
