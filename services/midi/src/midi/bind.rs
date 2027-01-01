//! The one rule of what can be mapped ([`Midi::bind`]), for a save and for a LEARN press, and the stock knob behind a code.
use super::{Host, Midi};
use crate::mappings::{Mapping, ACTION, MAX_CODE, STOCK};
use crate::source;
use dkrt_abi::binding::TargetId;
use dkrt_abi::core_api::CoreApi;
use dkrt_abi::parameter::TrackLimits;
use dkrt_abi::provider::Status;
use dkrt_sdk::{E_CONTRACT, E_NOT_FOUND, E_RANGE, E_UNMAPPABLE};
use dkrt_svc_device_knob_rows::{self as knob_rows, StockNames, StockRow};

/// The row of the stock knob of `m`. `E_UNMAPPABLE`: no knob at its code, or a mapping that was made for another knob at this code.
fn knob_row<'a, H: Host, C: CoreApi>(
    host: &'a H,
    core: &C,
    m: &Mapping,
) -> Result<&'a StockRow, Status> {
    match host.stock_row(core, u32::from(m.code)) {
        Some(row)
            if knob_rows::is_knob(row)
                && (m.param == TargetId::new(0, 0)
                    || m.param == TargetId::new(knob_rows::check(row), 0)) =>
        {
            Ok(row)
        }
        _ => Err(E_UNMAPPABLE),
    }
}

/// The names of the stock knob of `m`; no service state is read. `E_CONTRACT`: not a stock knob, for which the caller asks `dk_param_info` itself. `E_UNMAPPABLE`
/// as [`knob_row`].
pub fn stock_names<H: Host, C: CoreApi>(
    host: &H,
    core: &C,
    m: &Mapping,
) -> Result<StockNames, Status> {
    if m.target_kind() != STOCK {
        return Err(E_CONTRACT);
    }
    knob_row(host, core, m).map(knob_rows::names)
}

impl<H: Host> Midi<H> {
    /// It completes `m` (the check of a stock knob, no code for a module's). `E_CONTRACT`: no mapping can have this kind or this source.
    pub(crate) fn bind<C: CoreApi>(
        &self,
        core: &C,
        m: &mut Mapping,
        limits: &TrackLimits,
    ) -> Result<(), Status> {
        if !m.kinds_fit() || !source::number_fits(m.source_kind(), m.number) {
            return Err(E_CONTRACT);
        }
        if m.target_kind() != STOCK {
            m.code = 0;
        }
        // by number, before any call into the firmware
        if !m.valid(limits) {
            return Err(E_RANGE);
        }
        // an action has no knob: its module may be away
        if m.target_kind() == ACTION {
            return Ok(());
        }
        let track = m.track();
        // the code of the knob if it is there now, to see that a mapping of it can act
        let code = if m.target_kind() == STOCK {
            let row = knob_row(&self.host, core, m)?;
            m.param = TargetId::new(knob_rows::check(row), 0);
            i32::from(m.code)
        } else {
            core.parameter_code(m.param, track)
        };
        if code >= 0 {
            if code as u32 > MAX_CODE {
                return Err(E_UNMAPPABLE);
            }
            if !self
                .host
                .parameter_set(code as u32, track)?
                .1
                .admits(limits, track)
            {
                return Err(E_RANGE);
            }
        } else if code != E_NOT_FOUND {
            // a module knob that is not there is saved: its module may be away, or the track has another machine
            return Err(code);
        }
        Ok(())
    }
}
