/* Stories of the peaks widget (<dk/ui/widgets/peaks.h>). */
#include <dk/ui/ui.h>
#include "../stories.h"

enum { PEAKS_FRAMES = 48000, PEAKS_COLS = 95 };

/* the whole sample over the 95 column plot box, the overview as the source */
static dk_peaks_view peaks_whole(const dk_sample_peak *overview)
{
    dk_peaks_view v = dk_peaks_view_make();
    v.frames = PEAKS_FRAMES;
    v.window.span = PEAKS_FRAMES;
    v.window.columns = PEAKS_COLS;
    v.overview = overview;
    v.bins = overview ? DK_STORY_WAVE_BINS : 0;
    return v;
}

/* the whole sample from its overview: one line for each column, the stock gain */
static void peaks_showcase(const dk_canvas *c)
{
    static dk_sample_peak overview[DK_STORY_WAVE_BINS];
    dk_sub_canvas box = dk_story_waveform_box(c);
    dk_peaks_view v = peaks_whole(overview);
    dk_story_waveform_peaks(overview, 0);
    dk_peaks_draw(&box.canvas, &v, 0);
}
/* no source: the zero line */
static void peaks_zero_line(const dk_canvas *c)
{
    dk_sub_canvas box = dk_story_waveform_box(c);
    dk_peaks_view v = peaks_whole(0);
    dk_peaks_draw(&box.canvas, &v, 0);
}
/* zoomed in: exact columns, one for each column of the window, alternating loud and quiet */
static void peaks_exact(const dk_canvas *c)
{
    static dk_sample_peak columns[PEAKS_COLS];
    dk_sub_canvas box = dk_story_waveform_box(c);
    dk_peaks_view v = peaks_whole(0);
    for (unsigned i = 0; i < PEAKS_COLS; i++) {
        int32_t amp = 3000 + (int32_t)(i % 19) * 1200;
        columns[i].min = (int16_t)-amp;
        columns[i].max = (int16_t)amp;
    }
    v.window.first = 12000;
    v.window.span = 1500;
    v.exact = columns;
    v.exact_cols = PEAKS_COLS;
    dk_peaks_draw(&box.canvas, &v, 0);
}
/* the new window is pending: the older one is kept and stretched over the columns it covers, the overview elsewhere */
static void peaks_held(const dk_canvas *c)
{
    static dk_sample_peak overview[DK_STORY_WAVE_BINS], held[PEAKS_COLS];
    dk_sub_canvas box = dk_story_waveform_box(c);
    dk_peaks_view v = peaks_whole(overview);
    dk_story_waveform_peaks(overview, 0);
    for (unsigned i = 0; i < PEAKS_COLS; i++) {
        held[i].min = -30000;
        held[i].max = (i & 1) ? 30000 : 12000;
    }
    v.window.first = 10000;
    v.window.span = 20000;
    v.held = held;
    v.held_first = 15000;
    v.held_span = 10000;
    v.held_cols = PEAKS_COLS;
    dk_peaks_draw(&box.canvas, &v, 0);
}
/* a quiet sample is lifted by the display gain, at most 8x; full scale is not */
static void peaks_quiet(const dk_canvas *c)
{
    static dk_sample_peak overview[DK_STORY_WAVE_BINS];
    dk_sub_canvas box = dk_story_waveform_box(c);
    dk_peaks_view v = peaks_whole(overview);
    for (unsigned i = 0; i < DK_STORY_WAVE_BINS; i++) {
        int32_t amp = 600 + (int32_t)(i % 64) * 20;
        overview[i].min = (int16_t)-amp;
        overview[i].max = (int16_t)amp;
    }
    dk_peaks_draw(&box.canvas, &v, 0);
}
/* a custom style: no gain and a wider margin */
static void peaks_style(const dk_canvas *c)
{
    static dk_sample_peak overview[DK_STORY_WAVE_BINS];
    dk_sub_canvas box = dk_story_waveform_box(c);
    dk_peaks_view v = peaks_whole(overview);
    dk_peaks_style style = dk_peaks_style_stock();
    dk_story_waveform_peaks(overview, 0);
    style.gain_max_q8 = 256;
    style.margin = 6;
    dk_peaks_draw(&box.canvas, &v, &style);
}

/* two hatched parts, one with its full side at its end and one at its start, and one of two columns */
static void peaks_hatched(const dk_canvas *c)
{
    static dk_sample_peak overview[DK_STORY_WAVE_BINS];
    static const dk_peaks_hatch parts[] = {{6000, 16000, DK_PEAKS_SIDE_END},
                                           {24000, 34000, DK_PEAKS_SIDE_FIRST},
                                           {42000, 43000, DK_PEAKS_SIDE_END}};
    dk_sub_canvas box = dk_story_waveform_box(c);
    dk_peaks_view v = dk_peaks_view_make();
    dk_story_waveform_peaks(overview, 0);
    v.frames = 48000;
    v.window.span = 48000;
    v.window.columns = PEAKS_COLS;
    v.overview = overview;
    v.bins = DK_STORY_WAVE_BINS;
    v.hatches = parts;
    v.hatch_count = 3;
    dk_peaks_draw(&box.canvas, &v, 0);
}

static const dk_story peaks_stories[] = {
    {"peaks-hatched", peaks_hatched, 0,
     "hatched parts: full at the end, full at the start, and one of two columns", DK_STORY_PAGE},
    {"peaks-showcase", peaks_showcase, 0,
     "the whole sample from its overview: one vertical line for each column", DK_STORY_PAGE},
    {"peaks-zero-line", peaks_zero_line, 0, "no source: the zero line", DK_STORY_PAGE},
    {"peaks-exact", peaks_exact, 0, "exact columns of a zoomed window, one for each column",
     DK_STORY_PAGE},
    {"peaks-held", peaks_held, 0,
     "while new peaks are not ready, the older ones show where they cover, and the overview elsewhere",
     DK_STORY_PAGE},
    {"peaks-quiet", peaks_quiet, 0, "a quiet sample is shown larger", DK_STORY_PAGE},
    {"peaks-style", peaks_style, 0, "a changed style: no gain and a wider margin", DK_STORY_PAGE},
};

const dk_story *dk_stories_widgets_peaks(unsigned *count)
{
    *count = (unsigned)(sizeof peaks_stories / sizeof peaks_stories[0]);
    return peaks_stories;
}
