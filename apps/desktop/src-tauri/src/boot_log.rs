//! `BootLog`: one Log line for each boot of the emulated firmware, from the controller's events: what started it (a load, or a restart the guest
//! asked for) and how long it took, with the DSP start where the boot reports it.
use digi_control::Handle;
use serde_json::Value;

#[cfg(test)]
mod tests;

/// The events [`BootLog`] reads.
const EVENTS: [&str; 2] = ["cpu.reset", "firmware.loaded"];

#[derive(Default)]
struct BootLog {
    /// The guest asked for a reset and the boot it began has not ended.
    restarting: bool,
}

impl BootLog {
    /// The line for `event`, when it ends a boot. A load applied in place (no `seconds`) boots nothing.
    fn line(&mut self, event: &Value) -> Option<String> {
        if event["kind"] == "cpu.reset" {
            self.restarting |= event["restart"] == "cold boot started";
            return None;
        }
        let seconds = event["seconds"].as_f64()?;
        let reason = if std::mem::take(&mut self.restarting) {
            "restart asked for by the firmware"
        } else {
            "firmware load"
        };
        let end = match (event["ok"].as_bool(), event["cancelled"].as_bool()) {
            (Some(true), _) => "booted",
            (_, Some(true)) => "boot cancelled",
            _ => "boot failed",
        };
        let reused = if event["dsp_start_reused"] == true {
            " (reused)"
        } else {
            ""
        };
        let dsp = event["dsp_start_seconds"]
            .as_f64()
            .map_or_else(String::new, |s| format!(", DSP start {s:.1} s{reused}"));
        Some(format!("Guest {end} ({reason}): {seconds:.1} s{dsp}"))
    }
}

/// Log the boots of the controller behind `handle` for as long as it runs.
pub(crate) fn follow(handle: &Handle) {
    let events = handle
        .events()
        .subscribe(Some(EVENTS.map(String::from).to_vec()));
    std::thread::spawn(move || {
        let mut boots = BootLog::default();
        while let Ok(event) = events.recv() {
            if let Some(line) = boots.line(&event) {
                log::info!(target: "emulator", "{line}");
            }
        }
    });
}
