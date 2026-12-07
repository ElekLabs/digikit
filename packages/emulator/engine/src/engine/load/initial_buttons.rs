//! The initial button states of a `firmware.load`: parsed, bounded and checked against the device's panel.

use super::*;

pub type InitialButtons = Vec<(u8, bool)>;

pub fn parse_initial_buttons(
    value: Option<&Value>,
) -> Result<Option<InitialButtons>, EngineError> {
    let Some(value) = value else { return Ok(None) };
    let values = value
        .as_array()
        .ok_or_else(|| EngineError::bad_params("initial_buttons must be an array"))?;
    if values.len() > 32 {
        return Err(EngineError::bad_params(
            "initial_buttons exceeds 32 transitions",
        ));
    }
    values
        .iter()
        .map(|value| {
            let code = value
                .get("code")
                .and_then(Value::as_u64)
                .and_then(|n| u8::try_from(n).ok())
                .ok_or_else(|| {
                    EngineError::bad_params("initial_buttons code must be a logical u8 button")
                })?;
            let down = value
                .get("down")
                .and_then(Value::as_bool)
                .ok_or_else(|| EngineError::bad_params("initial_buttons down must be boolean"))?;
            Ok((code, down))
        })
        .collect::<Result<Vec<_>, _>>()
        .map(Some)
}

pub fn validate_initial_buttons(
    panel: &plusdrive_format::device_profile::PanelProfile,
    buttons: &[(u8, bool)],
) -> Result<(), EngineError> {
    let mut held = [0u8; 16];
    for &(code, down) in buttons {
        let (channel, bit) = panel
            .button(code)
            .ok_or_else(|| EngineError::bad_params("unknown initial logical button"))?;
        let mask = &mut held[channel as usize];
        let was_down = *mask & (1 << bit) != 0;
        if was_down == down {
            return Err(EngineError::bad_params(
                "initial_buttons must be transitions from the initial released state",
            ));
        }
        if down {
            *mask |= 1 << bit;
        } else {
            *mask &= !(1 << bit);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
