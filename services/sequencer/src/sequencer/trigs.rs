//! The two verbs of the trig edit on [`Sequencer`] (docs/plans/sequencer-change.md 12.10): `trigs` reads the trigs of a track, `edit_trigs` changes them through the firmware's setters.
use super::*;
use crate::pattern_trigs::{PatternTrigs, TrackTrigs};
use crate::trig_edit::{Op, TrigEdit};

impl<P: PassCounters, T: TracksFacet> Sequencer<P, T> {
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
        self.check_track(track)?;
        if TrackOwners::owner(core, track) != consumer || consumer == 0 {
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
        edit.within(TrackLength::<F>::of(track)?.min(setters))
            .map_err(|_| E_RANGE)?;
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
