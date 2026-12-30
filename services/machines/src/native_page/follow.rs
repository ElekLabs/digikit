//! The follower of a playing voice for the visible native page: the one owner of "which track's position is published for the page on screen" and of the redraws that keep the
//! page's playhead moving (docs/plans/syntakt-pages.md "Waveform page, all devices").
//!
//! A page asks for the position with `FLAG_PLAYHEAD`. The draw hook says what it drew (`drawn`): a page that asks selects its track, any other page clears the selection. The
//! tick (`tick`, once per UI pass) redraws the page `PERIOD_BLOCKS` apart (20 times a second of block-clock time) only while the page still shows on top and the voice of the
//! track is sounding, plus once after it stopped so the line goes. A page that does not ask costs nothing (no selection, no tick work); a voice on another track costs nothing.
//! Effects (the runtime's playhead, the firmware's view) come in as traits, so a host test runs the rules over fakes. UI task only.

/// 20 redraws a second at the 1500 Hz block clock.
pub const PERIOD_BLOCKS: u32 = 75;

/// The runtime's playhead (`dk_playhead_select`, `dk_playhead_position`). Selecting the same track again is harmless.
pub trait Voice {
    fn select(&mut self, track: u32);
    fn clear(&mut self);
    /// Whether the voice of `track` is sounding now; false for any refusal (the runtime logs it once).
    fn sounding(&mut self, track: u32) -> bool;
}

/// The firmware's screen.
pub trait Screen {
    /// Is `owner`, the firmware's top view when the page was drawn, still the top view? The machine page's own view is a part of it, so the top view is what tells the page is on screen.
    fn on_top(&mut self, owner: usize) -> bool;
    /// The track the page of `view` shows when its page asks for the position; `None` otherwise (the module went, another page is selected).
    fn asking(&mut self, view: usize) -> Option<u32>;
    fn invalidate(&mut self, view: usize);
}

/// The selection and the redraw clock.
#[derive(Clone, Copy, Default)]
pub struct Follow {
    view: usize,
    owner: usize,
    track: Option<u32>,
    sounding: bool,
    last: Option<u32>,
}

impl Follow {
    pub const fn new() -> Self {
        Follow {
            view: 0,
            owner: 0,
            track: None,
            sounding: false,
            last: None,
        }
    }

    /// The track that is followed.
    pub fn track(&self) -> Option<u32> {
        self.track
    }

    /// The draw hook drew `view` while `owner` was the top view: `asks` is the track when the page drawn asks for the position, else `None`. Safe to repeat.
    pub fn drawn(&mut self, view: usize, owner: usize, asks: Option<u32>, voice: &mut impl Voice) {
        match asks {
            Some(track) => {
                self.view = view;
                self.owner = owner;
                if self.track != Some(track) {
                    voice.select(track);
                    self.track = Some(track);
                    self.sounding = false;
                }
            }
            None => self.stop(voice),
        }
    }

    /// Nothing is followed any more (another page, the page left the screen, the service goes). Safe to repeat.
    pub fn stop(&mut self, voice: &mut impl Voice) {
        if self.track.take().is_some() {
            voice.clear();
        }
        self.sounding = false;
    }

    /// One UI pass at block clock `blocks` (0: no counter, nothing is redrawn).
    pub fn tick(&mut self, blocks: u32, voice: &mut impl Voice, screen: &mut impl Screen) {
        let Some(track) = self.track else {
            return;
        };
        if blocks == 0
            || self
                .last
                .is_some_and(|l| blocks.wrapping_sub(l) < PERIOD_BLOCKS)
        {
            return;
        }
        self.last = Some(blocks);
        if !screen.on_top(self.owner) || screen.asking(self.view) != Some(track) {
            self.stop(voice);
            return;
        }
        let now = voice.sounding(track);
        if now || self.sounding {
            screen.invalidate(self.view);
        }
        self.sounding = now;
    }
}

#[cfg(test)]
mod tests;
