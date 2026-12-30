/// The visible frames of a sample and the columns they are drawn in: `first ..= first + span` over `columns` columns. `repr(C)` and three words: it is `dk_frame_window` of
/// `<dk/sample/frame_window.h>`, the first part of the view `dk_sample_viewport_sync` writes. The C header owns the frame-to-column rule; nothing here converts.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FrameWindow {
    /// The first visible frame.
    pub first: u32,
    /// The visible frames: the whole sample at 1x, at least one frame per column when zoomed in.
    pub span: u32,
    /// The columns the window is drawn in (the plot width the viewport was given).
    pub columns: u32,
}
