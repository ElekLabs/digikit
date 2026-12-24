//! What a turn on a parameter row may do on the page's track, decided before anything is stored: the service steps a module's row, leaves the turn to the stock page, or
//! refuses a track that can hold none of our machines (`machine_tracks`: the analog tracks of the Syntakt).
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::fw::Fw;

/// The gate of one turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowGate {
    /// The track can hold none of our machines: a turn on a module's row is consumed and nothing is stored. It must not pass on, as the stock code would write.
    Refused,
    /// A mode key or a step key is held: the stock page owns the turn.
    Stock,
    /// The service steps the row.
    Step,
}

impl RowGate {
    /// The gate of a turn on `track` of the device `core` runs on. The track is judged first, so a held key never hands a refused track to the stock code.
    pub fn of<C: CoreApi>(core: &C, fw: &impl Fw, track: u32) -> RowGate {
        if track >= crate::machine_tracks::of(core.device_id()) {
            RowGate::Refused
        } else if fw.leaves_turn_to_stock() {
            RowGate::Stock
        } else {
            RowGate::Step
        }
    }
}

#[cfg(test)]
mod tests;
