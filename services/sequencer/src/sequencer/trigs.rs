//! The two verbs of the trig edit on [`Sequencer`] (docs/plans/sequencer-change.md 12.10): `trigs` reads the trigs of a track, `edit_trigs` changes them through the firmware's setters.
use super::*;
use crate::pattern::trig_edit::{Op, TrigEdit};
use crate::pattern::trigs::{PatternTrigs, TrackTrigs};
use dkrt_sdk::proto::E_STATE;

impl<P: PassCounters + TrigStateHome, const DEVICE: u32> Sequencer<P, DEVICE> {
    /// Which steps of `track` carry a trig and which are muted, in the pattern the track plays now. Any module may read; the steps are those of the track's length. `E_RANGE` for a track the device lacks, the errors of [`PatternTrigs::read`] otherwise.
    pub fn trigs<F: PatternFields, G: PatternTrigs>(
        &self,
        track: u32,
    ) -> Result<TrackTrigs, Status> {
        self.check_track(track)?;
        let length = TrackLength::<F>::of(track)?;
        Ok(G::read(track)?.below(length))
    }

    /// `consumer` changes the trigs of `track` it owns (`shape_claim`) in one go, in the UI task (the service cannot tell the task; the import's doc says it). Every check comes first and a refused edit changes nothing:
    /// the track is the device's (`E_RANGE`), the caller owns it (`E_CLAIMED`, as for a mask), no step is at or past the smaller of the track's length by the firmware's wrap rule (`F`, what the pass plays, a step list included) and
    /// the length the setters compare a step with (the track's own length word in a mode other than 0, else the pattern's; they skip a step past it silently), `E_RANGE`, and the Track object the setters would write is the record the tick reads (`E_BUSY`). That object is
    /// taken once and every setter call gets it, so the edit lands whole in the pattern that played when it began, whatever is selected meanwhile. Then only the steps that change anything are made, lowest first: a set
    /// on a muted trig changes it (it unmutes), a set on a plain trig makes no call, so the same edit again makes none.
    pub fn edit_trigs<C: CoreApi, F: PatternFields, G: PatternTrigs>(
        &mut self,
        core: &C,
        consumer: u8,
        track: u32,
        edit: &TrigEdit,
    ) -> Result<(), Status> {
        self.change_trigs::<C, F, G>(core, consumer, track, |limit| {
            edit.within(limit).map_err(|_| E_RANGE)?;
            Ok(*edit)
        })
    }

    /// Mute the trigs of `track` that its step mask rests, the Freeze of docs/plans/sequencer-change.md 12.10: the mask the trig keys show (`StepMasks::shown`: the one in force in the pass playing now, the first
    /// mask while the transport is stopped `X`), read by the one rule of `StepMask::plays` in [`TrigEdit::mute_rested`]; the trigs that play are untouched. The checks, the target and the cost are those of
    /// [`Sequencer::edit_trigs`]; a track with no such mask has nothing to freeze, `E_STATE`, and nothing changes. Made twice it does nothing the second time.
    pub fn freeze_rests<C: CoreApi, F: PatternFields, G: PatternTrigs, X: Transport>(
        &mut self,
        core: &C,
        consumer: u8,
        track: u32,
    ) -> Result<(), Status> {
        self.change_trigs::<C, F, G>(core, consumer, track, |limit| {
            let mask = Self::shaping()
                .shown(core, track, P::pass(track), X::stopped())
                .ok_or(E_STATE)?;
            Ok(TrigEdit::mute_rested(&mask, limit))
        })
    }

    /// The one path of a trig change: the checks, the one resolution of the target and the setter calls. `edit` makes the edit from `limit`, the smaller of the track's length and the setters' length (a step
    /// at or past it cannot be made), and may refuse; nothing has been changed until it returned.
    fn change_trigs<C: CoreApi, F: PatternFields, G: PatternTrigs>(
        &mut self,
        core: &C,
        consumer: u8,
        track: u32,
        edit: impl FnOnce(u32) -> Result<TrigEdit, Status>,
    ) -> Result<(), Status> {
        self.check_track(track)?;
        if Self::shaping().owner(core, track) != consumer || consumer == 0 {
            return Err(E_CLAIMED);
        }
        // the setters compare a step with the track's own length word in a mode other than 0 and with the pattern's length in mode 0, and skip it when it is not below (no step list, which only the wrap rule knows)
        let f = F::read(track)?;
        let setters = u32::try_from(if f.mode != 0 {
            f.track_length
        } else {
            f.pattern_length
        })
        .unwrap_or(0);
        let edit = edit(TrackLength::<F>::of(track)?.min(setters))?;
        // the target and the trigs are one resolution: a tick cannot make the trigs those of one pattern and the writes go to another
        let (target, trigs) = G::target(track)?;
        let live = edit.changing(&trigs);
        for (step, op) in live.ops() {
            match op {
                Op::Set => G::set(target, step),
                Op::Clear => G::clear(target, step),
                Op::Mute => G::mute(target, step),
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
