//! What a control chunk produced that the webview has not seen yet: the last frame and the panel LEDs.

use super::*;

/// A frame a control chunk produced and the panel LED values (and RGB) it consumed, kept until the webview's next snapshot.
#[derive(Default)]
pub(super) struct Held {
    pub(super) frame: Option<Vec<u8>>,
    pub(super) leds: Option<(String, Option<String>)>,
}

impl Held {
    /// Give the webview a frame a control chunk consumed.
    pub(super) fn give(&mut self, mut snapshot: Snapshot) -> Snapshot {
        if snapshot.frame.is_none() {
            snapshot.frame = self.frame.take();
        } else {
            self.frame = None;
        }
        if snapshot.leds.is_none() {
            if let Some((leds, rgb)) = self.leds.take() {
                snapshot.leds = Some(leds);
                snapshot.rgb = rgb;
            }
        } else {
            self.leds = None;
        }
        snapshot
    }

    /// Keep the frame and LEDs of a chunk the webview has not seen.
    pub(super) fn keep(&mut self, snapshot: &Snapshot) {
        if snapshot.frame.is_some() {
            self.frame = snapshot.frame.clone();
        }
        if let Some(leds) = &snapshot.leds {
            self.leds = Some((leds.clone(), snapshot.rgb.clone()));
        }
    }

    /// Hold the first snapshot of a restored runtime: the webview's pump never sees the restore.
    pub(super) fn first(&mut self, first: Snapshot) {
        self.frame = first.frame;
        self.leds = first.leds.map(|leds| (leds, first.rgb));
    }

    /// Drop both: the runtime they came from is gone.
    pub(super) fn clear(&mut self) {
        self.frame = None;
        self.leds = None;
    }
}
