//! `TrigLed`: the colour of a trig key whose trig the track's step mask rests (docs/plans/sequencer-change.md 12.5, finding 205).
//!
//! The grid's step loop sets the LED of each step key with `(layer, value)`: a trig that plays in layer 2 with the device's plain value, and in layer 3 with the same value when the step has a lock
//! of any parameter (a trig with a lock and a lock alone write the same). A programmed trig that the mask in force rests in the pass playing now shows another value, the device's (`TrigLook::rested`),
//! in the layer the loop chose, so the stock treatment of a locked step stays. A layer 3 write is a trig only when the step's trig bit says so (`StepTrigs`), asked after the mask has rested the step.
//! Everything else the loop writes (the playhead, a selected or muted trig, a step past the length, a Euclid step) is left as it is, and so is a track no module shapes. The decision is a pure test of the write;
//! the reads of state are `StepMasks::rests`, in a masked section, and for a rested layer 3 write one trig bit.
use crate::firmware::pass_counters::PassCounters;
use crate::firmware::transport::Transport;
use crate::leds::led_write::LedWrite;
use crate::leds::trig_look::TrigLook;
use crate::pattern::fields::StepTrigs;
use crate::trig_state::TrigState;
use dkrt_abi::core_api::CoreApi;

/// The layer of the loop's write for a trig that plays or is muted (finding 205 section 1).
pub const LAYER_TRIG: u32 = 2;
/// The layer of a step with a lock of any parameter (finding 205 section 5b). The loop's other layers (1 off, 4 the step being edited) are not recoloured.
pub const LAYER_LOCKED: u32 = 3;

pub struct TrigLed;

impl TrigLed {
    /// A write that may be a plain trig: the value the loop gives a programmed trig that plays and is neither muted nor edited, in layer 2, or in layer 3 where a lock alone writes it too.
    fn may_be_plain_trig(write: &LedWrite, look: TrigLook) -> bool {
        matches!(write.layer(), LAYER_TRIG | LAYER_LOCKED) && write.value() == look.plain()
    }

    /// The value to give the setter instead of the loop's, when `write` is a plain trig the track's mask rests in the pass its counter shows. `None` leaves the write as it is. The pass is read
    /// from the firmware's counter of the track (`P`), as the trig builder's hook reads it. With the transport stopped (`X`) the next start plays the track's first mask, so the keys show that
    /// one (none rested without it); a paused transport keeps showing the pass that is paused.
    pub fn recolour<C: CoreApi, P: PassCounters, X: Transport, T: StepTrigs>(
        core: &C,
        state: &TrigState,
        write: &LedWrite,
        look: TrigLook,
    ) -> Option<u32> {
        if !Self::may_be_plain_trig(write, look) {
            return None;
        }
        let rests = state.masks().rests(
            core,
            write.track(),
            write.step(),
            P::pass(write.track()),
            X::stopped(),
        );
        if !rests {
            return None;
        }
        // a layer 3 write is a trig only with its trig bit; a pattern that cannot be read claims nothing
        let is_trig = write.layer() == LAYER_TRIG
            || T::has_trig(write.track(), write.step()).unwrap_or(false);
        is_trig.then_some(look.rested())
    }
}

#[cfg(test)]
mod tests;
