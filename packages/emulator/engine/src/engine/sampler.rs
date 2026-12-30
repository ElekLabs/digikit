//! A memory sampler: the guest longwords at some addresses read at fixed steps of emulated time, inside the run.
//!
//! The host asked for the series in one request, so the spacing is the emulator's own time and no round trip sits between two reads. The
//! sampler owns the schedule (the first read at the start, each next one `every` after the scheduled one, never after the actual one, so a
//! chunk that overshoots does not stretch the series) and the series; the job reads the memory and hands the values in.

use serde_json::{Value, json};

/// Most reads one request may ask for (a series is returned whole in one reply).
pub const MAX_SAMPLES: u64 = 100_000;
/// Most addresses one request may ask for.
pub const MAX_ADDRS: usize = 64;

/// One read of all addresses: the emulated time it was taken at (base-rate instructions since ready) and the longwords.
struct Sample {
    at: u64,
    values: Vec<Option<u32>>,
}

pub struct Sampler {
    addrs: Vec<u32>,
    every: u64,
    left: u64,
    next: u64,
    series: Vec<Sample>,
}

impl Sampler {
    /// `count` reads of `addrs`, the first at emulated time `start`, then one every `every` (both in base-rate instructions).
    pub fn new(addrs: Vec<u32>, every: u64, count: u64, start: u64) -> Result<Self, String> {
        if addrs.is_empty() || addrs.len() > MAX_ADDRS {
            return Err(format!("addrs is 1 to {MAX_ADDRS} addresses"));
        }
        if count == 0 || count > MAX_SAMPLES {
            return Err(format!("count is 1 to {MAX_SAMPLES}"));
        }
        if every == 0 {
            return Err("every is at least 1".into());
        }
        Ok(Self {
            addrs,
            every,
            left: count,
            next: start,
            series: Vec::new(),
        })
    }

    pub fn addrs(&self) -> &[u32] {
        &self.addrs
    }

    /// The emulated time the next read is scheduled at.
    pub fn next_at(&self) -> u64 {
        self.next
    }

    /// The next read is due at emulated time `elapsed`.
    pub fn due(&self, elapsed: u64) -> bool {
        self.left > 0 && elapsed >= self.next
    }

    pub fn done(&self) -> bool {
        self.left == 0
    }

    /// Take the read made at `elapsed`.
    pub fn take(&mut self, elapsed: u64, values: Vec<Option<u32>>) {
        debug_assert!(self.due(elapsed));
        self.series.push(Sample {
            at: elapsed,
            values,
        });
        self.left -= 1;
        self.next += self.every;
    }

    /// `{samples: [{at, values: [longword | null]}]}`.
    pub fn result(&self) -> Value {
        let samples: Vec<Value> = self
            .series
            .iter()
            .map(|s| json!({"at": s.at, "values": s.values}))
            .collect();
        json!({"addrs": self.addrs, "samples": samples})
    }
}

#[cfg(test)]
mod tests;
