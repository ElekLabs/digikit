//! What a machine's voice tells besides its output: that it ended, where it reads and what it publishes for the screen.

use super::{Check, Trace};
use serde::Deserialize;
use serde_json::{Value, json};

/// What the published position of a voice must be.
#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Playhead {
    /// The frame that the voice reads.
    Reading,
    Off,
}

/// The place of the read position in the state words of a voice.
const READ: usize = 2;

impl Check {
    pub(super) fn voice_ends(
        &self,
        trace: &Trace,
        observed: &mut Value,
        expected: &mut Value,
    ) -> Result<Option<String>, String> {
        let after = self.after.unwrap_or(0);
        let within = self.within.ok_or("the check needs a number \"within\"")?;
        let at = trace.active.iter().position(|word| word & 0xff == 0);
        *observed = json!({ "endedAtBlock": at, "word": at.map(|k| trace.active[k]) });
        expected["noteOnMark"] = json!(0);
        Ok(match at {
            None => Some("the voice never ended".into()),
            Some(at) if at <= after => Some(format!("the voice ended already in block {at}")),
            Some(at) if at > within => Some(format!(
                "the voice ended only in block {at} (limit {within})"
            )),
            Some(at) => (trace.active[at] & 0xff00 != 0)
                .then(|| "the note-on mark is not cleared when the voice ends".into()),
        })
    }

    pub(super) fn cursor(
        &self,
        trace: &Trace,
        observed: &mut Value,
    ) -> Result<Option<String>, String> {
        let index = self.index.ok_or("the check needs a number \"index\"")?;
        let want = self.equals.ok_or("the check needs a number \"equals\"")?;
        let block = Self::window(trace.cursor.len(), self.blocks).start;
        let word = trace
            .cursor
            .get(block)
            .and_then(|words| words.get(index))
            .copied()
            .flatten();
        *observed = json!({ "word": word });
        Ok((word != Some(want)).then(|| match word {
            Some(word) => format!("the read position is {word} after block {block}, wanted {want}"),
            None => format!("no read position after block {block}"),
        }))
    }

    /// Bit 31 of the word says that the voice sounds, bits 25 to 28 the pool slot and the bits below the frame.
    pub(super) fn playhead(
        &self,
        trace: &Trace,
        observed: &mut Value,
    ) -> Result<Option<String>, String> {
        let want = self.is.ok_or("the check needs \"is\"")?;
        let slot = self.slot.unwrap_or(0);
        for block in Self::window(trace.output.len(), self.blocks) {
            let Some(&word) = trace.playhead.get(block) else {
                return Ok(Some(format!("no playhead word after block {block}")));
            };
            let (active, frame, named) = (word >> 31 == 1, word & 0x1ff_ffff, (word >> 25) & 15);
            *observed = json!({ "word": word, "active": active, "frame": frame, "slot": named });
            let reading = trace
                .cursor
                .get(block)
                .and_then(|words| words.get(READ))
                .copied()
                .flatten();
            let failure = match want {
                Playhead::Off => (word != 0).then(|| format!("the playhead word is {word}, not 0")),
                Playhead::Reading if !active => Some("the playhead is off".into()),
                Playhead::Reading if named != slot => {
                    Some(format!("the playhead names slot {named}, wanted {slot}"))
                }
                Playhead::Reading if (word >> 29) & 3 != 0 => {
                    Some("the voice set the generation bits of the playhead word".into())
                }
                Playhead::Reading => (Some(frame) != reading)
                    .then(|| format!("the playhead frame is {frame}, the voice reads {reading:?}")),
            };
            if let Some(failure) = failure {
                return Ok(Some(format!("after block {block}: {failure}")));
            }
        }
        Ok(None)
    }
}

#[cfg(test)]
mod tests;
