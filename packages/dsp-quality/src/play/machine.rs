//! A play of a machine through the voice adapter.

mod pool;

use std::path::Path;

use sharc_native::GenCore;

use self::pool::Pool;
use super::{Trace, before_note::BeforeNote};
use crate::{
    machine::{MachineRig, placement::MachineBuild, record_word_address, spec::MachineSpec},
    plan::{Event, Input, PlayCase, Step},
};

const VELOCITY: u32 = 100;

pub(super) struct Machine<'a> {
    pub(super) core: &'static GenCore,
    pub(super) spec: &'a MachineSpec,
    pub(super) built: &'a MachineBuild,
}

impl Machine<'_> {
    /// Play `case`, with the memory of a new voice filled with NaN words, or with words of `fill_seed`. `right` reads
    /// the second voice of the pair after each block. Time 0 of the trace is the first block that the voice puts out
    /// for a note.
    pub(super) fn render(
        &self,
        case: &PlayCase,
        dir: &Path,
        right: bool,
        fill_seed: Option<u32>,
    ) -> Result<Trace, String> {
        let Input::Note { note, velocity } = case.play else {
            return Err("A machine plays a note.".into());
        };
        let spec = self.spec;
        let mut rig = MachineRig::open(
            self.core,
            spec,
            self.built,
            case.track.unwrap_or(0),
            fill_seed,
        )?;
        let pool = Pool::publish(&mut rig, self.built, spec, &case.samples, dir)?;
        let mut extra = vec![(self.built.state, 6)];
        extra.extend(pool.count_word());
        let playhead = case
            .playhead_on
            .map(|track| self.publishes_playhead(&mut rig, track))
            .transpose()?;
        extra.extend(playhead.map(|word| (word, 1)));
        let delay = spec.layout.delay();
        let mut trace = Trace::default();
        for (index, step) in case.steps.iter().enumerate() {
            set(&mut rig, spec, &step.values)?;
            let first = (index == 0).then_some(Event::Note { note, velocity });
            let event = step.event.or(first);
            let starts = self.apply(&mut rig, &pool, event)?;
            // the voice puts out its blocks before those of a note
            let lead = if starts { delay } else { 0 };
            if lead != 0 {
                trace.before.push(BeforeNote {
                    step: index,
                    at: trace.output.len(),
                    heard: Vec::new(),
                });
            }
            for n in 0..step.blocks + lead {
                if let Some(each) = &step.each {
                    // a value acts on what comes out in its call, also after the blocks before a note
                    set_each(
                        &mut rig,
                        spec,
                        step,
                        n.saturating_sub(lead).min(each.values.len() - 1),
                    )?;
                }
                let block = rig.block(false, &extra)?;
                let odd = right.then(|| rig.odd_block()).transpose()?;
                trace.instructions.push(block.instructions);
                if let Some(word) = playhead {
                    // the block tail of the runtime takes the word and clears it
                    rig.poke(word / 4, 0);
                    rig.poke(self.data("_dk_playhead_age")? / 4, 0);
                }
                let k = trace.output.len();
                let mut words = block.extra.into_iter();
                let cursor = words.next().unwrap_or_default();
                let count = pool
                    .count_word()
                    .and_then(|_| words.next()?.first().copied().flatten())
                    .unwrap_or(0);
                let published = playhead
                    .and_then(|_| words.next()?.first().copied().flatten())
                    .unwrap_or(0);
                if trace.implicit_failure.is_none() {
                    trace.implicit_failure = if count != 0 {
                        Some(format!("the pool's count word is {count}, not 0"))
                    } else {
                        block.implicit_failure
                    }
                    .map(|why| {
                        let before = if n < lead {
                            "the block before the note at "
                        } else {
                            ""
                        };
                        format!("{before}block {k}: {why}")
                    });
                }
                let odd = odd.unwrap_or([0.0; 32]);
                let heard = std::array::from_fn(|i| {
                    if i < 32 {
                        block.samples[i]
                    } else {
                        odd[i - 32]
                    }
                });
                if n < lead {
                    if let Some(before) = trace.before.last_mut() {
                        before.heard.push(heard);
                    }
                    continue;
                }
                trace.output.push(heard);
                trace.cursor.push(cursor);
                trace.active.push(block.active);
                trace.playhead.push(published);
            }
        }
        Ok(trace)
    }

    /// What the voice puts out where `before` was heard when the note of its step, a later one, does not come.
    pub(super) fn rest(
        &self,
        case: &PlayCase,
        dir: &Path,
        right: bool,
        before: &BeforeNote,
    ) -> Result<Vec<[f32; 64]>, String> {
        let mut held = case.clone();
        held.steps.truncate(before.step + 1);
        if let Some(step) = held.steps.last_mut() {
            step.event = None;
            step.blocks = before.heard.len();
            // the blocks before a note take the first of the values that change
            if let Some(each) = &mut step.each {
                each.values.truncate(1);
            }
        }
        let mut output = self.render(&held, dir, right, None)?.output;
        let first = output.len() - before.heard.len();
        Ok(output.split_off(first))
    }

    /// Whether a note starts with `event`.
    fn apply(
        &self,
        rig: &mut MachineRig<'_>,
        pool: &Pool,
        event: Option<Event>,
    ) -> Result<bool, String> {
        Ok(match event {
            None => false,
            Some(Event::Note { note, velocity }) => {
                rig.set_note(f64::from(note), velocity.unwrap_or(VELOCITY));
                rig.trigger();
                true
            }
            Some(Event::Strike) => {
                rig.trigger();
                true
            }
            Some(Event::Release) => {
                rig.release();
                false
            }
            Some(Event::VoiceOff) => {
                if !self.spec.layout.has_record() {
                    return Err("The voice of this device has no record word to clear.".into());
                }
                rig.poke(record_word_address(rig.voice()), 0);
                false
            }
            Some(Event::Replaced { slot }) => {
                pool.replace(rig, slot)?;
                false
            }
        })
    }

    fn data(&self, symbol: &str) -> Result<u32, String> {
        self.built
            .data
            .get(symbol)
            .copied()
            .ok_or_else(|| format!("the image has no data symbol {symbol}"))
    }

    /// Select `track` for the screen; the address of the published word.
    fn publishes_playhead(&self, rig: &mut MachineRig<'_>, track: u32) -> Result<u32, String> {
        rig.poke(self.data("_dk_playhead_sel")? / 4, track + 1);
        self.data("_dk_playhead")
    }
}

fn set(rig: &mut MachineRig<'_>, spec: &MachineSpec, values: &[f32]) -> Result<(), String> {
    for (param, &value) in spec.params.iter().zip(values) {
        rig.set_param(&param.id, spec.word(value))?;
    }
    Ok(())
}

fn set_each(
    rig: &mut MachineRig<'_>,
    spec: &MachineSpec,
    step: &Step,
    n: usize,
) -> Result<(), String> {
    let Some(each) = &step.each else {
        return Ok(());
    };
    let param = spec
        .params
        .get(each.index)
        .ok_or("each names no parameter")?;
    rig.set_param(&param.id, spec.word(each.values[n]))
}
