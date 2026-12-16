/// What a [`SampleViewport`](crate::SampleViewport) shows after a call: the view and what a page needs to draw and to turn a knob. `repr(C)` and five words: it is the output
/// record of the SDK call `dk_sample_viewport_sync` (`<dk/platform/sample_viewport.h>`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ViewportReading {
    /// The first visible frame. The view is `first ..= first + span` (both ends inside the sample).
    pub first: u32,
    /// The visible frames: the whole sample at 1x, at least one frame per column when zoomed in.
    pub span: u32,
    /// 1 when END is the active marker, 0 for START.
    pub end_active: u32,
    /// The zoom as a Q8 ratio of the sample to the view (256 is 1x), the exact value of `span`.
    pub ratio_q8: u32,
    /// How many raw word units one column is worth at this zoom (at least 1): a knob step of one or two columns is this much, or twice.
    pub word_per_column: u32,
}
