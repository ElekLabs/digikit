//! `input.schedule` and `inputs.recorded`: inputs placed at an emulated time.

use super::*;

impl Controller {
    pub(super) fn rpc_schedule(&mut self, p: &Params) -> RpcResult {
        let events = p
            .get("events")
            .and_then(Value::as_array)
            .ok_or_else(|| RpcError::bad_params("events must be an array"))?;
        let parsed = scenario::parse_scenario(&json!({
            "name": "schedule", "instructions": 1, "events": events,
        }))
        .map_err(RpcError::bad_params)?;
        let placed = self.engine.place_events(parsed.events)?;
        Ok(json!({"placed": placed}))
    }

    pub(super) fn rpc_recorded(&mut self) -> RpcResult {
        let scenario = self.engine.recorded_scenario()?;
        Ok(json!({"scenario": scenario}))
    }
}
