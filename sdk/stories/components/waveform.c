/* Stories of the waveform component (<dk/ui/components/waveform.h>). */
#include <dk/ui/ui.h>
#include "../stories.h"

enum { WAVE_FRAMES = 48000, WAVE_COLS = 95 };

/* a view of the whole sample with the given markers; the caller sets status and the rest */
static dk_waveform_view whole(const dk_sample_peak *peaks, uint32_t start, uint32_t end)
{
    dk_waveform_view v = dk_waveform_view_make();
    v.status = DK_WAVEFORM_READY;
    v.frames = WAVE_FRAMES;
    v.window.span = WAVE_FRAMES;
    v.window.columns = WAVE_COLS;
    v.start_frame = start;
    v.end_frame = end;
    v.overview = peaks;
    v.bins = DK_STORY_WAVE_BINS;
    return v;
}

/* the whole sample as the SHOT page shows it: peaks, both markers, the rail */
static void waveform_showcase(const dk_canvas *c)
{
    static dk_sample_peak peaks[DK_STORY_WAVE_BINS];
    dk_sub_canvas box = dk_story_waveform_box(c);
    dk_waveform_view v = whole(peaks, 4800, 43200);
    dk_story_waveform_peaks(peaks, 0);
    v.active = DK_RANGE_END;
    dk_waveform_draw(&box.canvas, &v, 0);
}
/* no sample: the zero line and the markers, no waveform */
static void waveform_empty(const dk_canvas *c)
{
    dk_sub_canvas box = dk_story_waveform_box(c);
    dk_waveform_view v = whole(0, 0, 127);
    v.status = DK_WAVEFORM_EMPTY;
    v.frames = 127;
    v.window.span = 127;
    v.bins = 0;
    dk_waveform_draw(&box.canvas, &v, 0);
}
/* the sample is loading: as empty, never a partial answer drawn as data (the peaks are given and ignored) */
static void waveform_loading(const dk_canvas *c)
{
    static dk_sample_peak peaks[DK_STORY_WAVE_BINS];
    dk_sub_canvas box = dk_story_waveform_box(c);
    dk_waveform_view v = whole(peaks, 4800, 43200);
    dk_story_waveform_peaks(peaks, 0);
    v.status = DK_WAVEFORM_LOADING;
    dk_waveform_draw(&box.canvas, &v, 0);
}
/* deep zoom: 95 exact columns over 1500 frames, START inside the view */
static void waveform_deep_zoom(const dk_canvas *c)
{
    static dk_sample_peak columns[WAVE_COLS];
    dk_sub_canvas box = dk_story_waveform_box(c);
    dk_waveform_view v = dk_waveform_view_make();
    for (unsigned i = 0; i < WAVE_COLS; i++) {
        int32_t amp = 3000 + (int32_t)(i % 19) * 1200;
        columns[i].min = (int16_t)-amp;
        columns[i].max = (int16_t)amp;
    }
    v.status = DK_WAVEFORM_READY;
    v.frames = WAVE_FRAMES;
    v.window.first = 12000;
    v.window.span = 1500;
    v.window.columns = WAVE_COLS;
    v.start_frame = 12600;
    v.end_frame = 40000;
    v.exact = columns;
    v.exact_cols = WAVE_COLS;
    dk_waveform_draw(&box.canvas, &v, 0);
}
/* both markers on the edges of the view: the flags flip inwards, the lines stay in the plot */
static void waveform_edges(const dk_canvas *c)
{
    static dk_sample_peak peaks[DK_STORY_WAVE_BINS];
    dk_sub_canvas box = dk_story_waveform_box(c);
    dk_waveform_view v = whole(peaks, 0, WAVE_FRAMES);
    dk_story_waveform_peaks(peaks, 0);
    dk_waveform_draw(&box.canvas, &v, 0);
}
/* both markers outside the view, over full-scale audio: the arrows read on it */
static void waveform_arrows_loud(const dk_canvas *c)
{
    static dk_sample_peak peaks[DK_STORY_WAVE_BINS];
    dk_sub_canvas box = dk_story_waveform_box(c);
    dk_waveform_view v = whole(peaks, 2000, 46000);
    dk_story_waveform_peaks(peaks, 1);
    v.window.first = 10000;
    v.window.span = 20000;
    dk_waveform_draw(&box.canvas, &v, 0);
}
/* both markers over full-scale audio, inside the view: the lines and flags read on it */
static void waveform_loud(const dk_canvas *c)
{
    static dk_sample_peak peaks[DK_STORY_WAVE_BINS];
    dk_sub_canvas box = dk_story_waveform_box(c);
    dk_waveform_view v = whole(peaks, 12000, 36000);
    dk_story_waveform_peaks(peaks, 1);
    dk_waveform_draw(&box.canvas, &v, 0);
}
/* the backing has no detail window: the overview is stretched and NO DETAIL is in the middle of the plot */
static void waveform_no_detail(const dk_canvas *c)
{
    static dk_sample_peak peaks[DK_STORY_WAVE_BINS];
    dk_sub_canvas box = dk_story_waveform_box(c);
    dk_waveform_view v = whole(peaks, 20000, 24000);
    dk_story_waveform_peaks(peaks, 0);
    v.status = DK_WAVEFORM_NO_DETAIL;
    v.window.first = 19000;
    v.window.span = 6000;
    dk_waveform_draw(&box.canvas, &v, 0);
}
/* a voice plays: the playhead is one inverted column over the full height, with no flag */
static void waveform_playhead(const dk_canvas *c)
{
    static dk_sample_peak peaks[DK_STORY_WAVE_BINS];
    dk_sub_canvas box = dk_story_waveform_box(c);
    dk_waveform_view v = whole(peaks, 4800, 43200);
    uint32_t playhead = 24000;
    dk_story_waveform_peaks(peaks, 1);
    v.playhead = &playhead;
    dk_waveform_draw(&box.canvas, &v, 0);
}
/* a playhead outside the view is not drawn */
static void waveform_playhead_outside(const dk_canvas *c)
{
    static dk_sample_peak peaks[DK_STORY_WAVE_BINS];
    dk_sub_canvas box = dk_story_waveform_box(c);
    dk_waveform_view v = whole(peaks, 4800, 43200);
    uint32_t playhead = 2000;
    dk_story_waveform_peaks(peaks, 0);
    v.window.first = 10000;
    v.window.span = 30000;
    v.playhead = &playhead;
    dk_waveform_draw(&box.canvas, &v, 0);
}
/* END before START (a crossed pair: the voice is silent): no rail */
static void waveform_crossed(const dk_canvas *c)
{
    static dk_sample_peak peaks[DK_STORY_WAVE_BINS];
    dk_sub_canvas box = dk_story_waveform_box(c);
    dk_waveform_view v = whole(peaks, 36000, 12000);
    dk_story_waveform_peaks(peaks, 0);
    dk_waveform_draw(&box.canvas, &v, 0);
}

static const dk_story waveform_stories[] = {
    {"waveform-showcase", waveform_showcase, 0,
     "the whole sample: peaks, START (dotted line, flag on top), END (active, solid line, flag below) and the rail between them (stock look: finding 207 section 6)",
     DK_STORY_PAGE},
    {"waveform-empty", waveform_empty, 0, "no sample: the zero line and the markers",
     DK_STORY_PAGE},
    {"waveform-loading", waveform_loading, 0,
     "the sample is loading: the zero line and the markers; the peaks given are not drawn",
     DK_STORY_PAGE},
    {"waveform-deep-zoom", waveform_deep_zoom, 0,
     "deep zoom over 1500 frames with exact columns; START is inside the view, END is an arrow",
     DK_STORY_PAGE},
    {"waveform-edges", waveform_edges, 0,
     "START and END on the two edges of the view: the flags hang inwards", DK_STORY_PAGE},
    {"waveform-arrows-loud", waveform_arrows_loud, 0,
     "both markers outside the view over full-scale audio: clear-haloed arrows, START's on top, END's below",
     DK_STORY_PAGE},
    {"waveform-loud", waveform_loud, 0,
     "both markers inside the view over full-scale audio: lines, flags and rail read on it",
     DK_STORY_PAGE},
    {"waveform-no-detail", waveform_no_detail, 0,
     "no detail window from the backing: the overview and NO DETAIL on a clear box in the plot",
     DK_STORY_PAGE},
    {"waveform-playhead", waveform_playhead, 0,
     "a playhead over full-scale audio: one inverted column over the full height, dark on the waveform, no flag",
     DK_STORY_PAGE},
    {"waveform-playhead-outside", waveform_playhead_outside, 0,
     "a playhead before the view is not drawn", DK_STORY_PAGE},
    {"waveform-crossed", waveform_crossed, 0, "END before START: both markers, no rail",
     DK_STORY_PAGE},
};

const dk_story *dk_stories_components_waveform(unsigned *count)
{
    *count = (unsigned)(sizeof waveform_stories / sizeof waveform_stories[0]);
    return waveform_stories;
}
