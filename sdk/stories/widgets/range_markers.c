/* Stories of the range markers (<dk/ui/widgets/range_markers.h>). */
#include <dk/ui/ui.h>
#include "../stories.h"

enum { MARKS_FRAMES = 48000, MARKS_COLS = 95 };

/* a window over the sample and the two markers; the markers draw over what is there, so a story that wants audio under them draws the peaks first */
static dk_range_markers_view marks_window(uint32_t first, uint32_t span, uint32_t start,
                                          uint32_t end, int active)
{
    dk_range_markers_view v = dk_range_markers_view_make();
    v.window.first = first;
    v.window.span = span;
    v.window.columns = MARKS_COLS;
    v.start_frame = start;
    v.end_frame = end;
    v.active = active;
    return v;
}
static void marks_under(const dk_canvas *box, uint32_t first, uint32_t span)
{
    static dk_sample_peak overview[DK_STORY_WAVE_BINS];
    dk_peaks_view p = dk_peaks_view_make();
    dk_story_waveform_peaks(overview, 1);
    p.frames = MARKS_FRAMES;
    p.window.first = first;
    p.window.span = span;
    p.window.columns = MARKS_COLS;
    p.overview = overview;
    p.bins = DK_STORY_WAVE_BINS;
    dk_peaks_draw(box, &p, 0);
}

/* both markers in view, START active: its line is solid with the flag on top, END's is dotted with the flag below, the rail between them */
static void range_markers_showcase(const dk_canvas *c)
{
    dk_sub_canvas box = dk_story_waveform_box(c);
    dk_range_markers_view v = marks_window(0, MARKS_FRAMES, 4800, 43200, DK_RANGE_START);
    dk_range_markers_draw(&box.canvas, &v, 0);
}
/* END is the active marker */
static void range_markers_end_active(const dk_canvas *c)
{
    dk_sub_canvas box = dk_story_waveform_box(c);
    dk_range_markers_view v = marks_window(0, MARKS_FRAMES, 4800, 43200, DK_RANGE_END);
    dk_range_markers_draw(&box.canvas, &v, 0);
}
/* over full-scale audio: the clear halo makes lines, flags and rail read */
static void range_markers_loud(const dk_canvas *c)
{
    dk_sub_canvas box = dk_story_waveform_box(c);
    dk_range_markers_view v = marks_window(0, MARKS_FRAMES, 12000, 36000, DK_RANGE_START);
    marks_under(&box.canvas, 0, MARKS_FRAMES);
    dk_range_markers_draw(&box.canvas, &v, 0);
}
/* both markers outside the window, over full-scale audio: an arrow at each side, pointing outwards */
static void range_markers_arrows(const dk_canvas *c)
{
    dk_sub_canvas box = dk_story_waveform_box(c);
    dk_range_markers_view v = marks_window(10000, 20000, 2000, 46000, DK_RANGE_START);
    marks_under(&box.canvas, 10000, 20000);
    dk_range_markers_draw(&box.canvas, &v, 0);
}
/* the markers on the two edges of the window: the triangles turn inwards */
static void range_markers_edges(const dk_canvas *c)
{
    dk_sub_canvas box = dk_story_waveform_box(c);
    dk_range_markers_view v = marks_window(0, MARKS_FRAMES, 0, MARKS_FRAMES, DK_RANGE_START);
    dk_range_markers_draw(&box.canvas, &v, 0);
}
/* END before START: both markers, no rail */
static void range_markers_crossed(const dk_canvas *c)
{
    dk_sub_canvas box = dk_story_waveform_box(c);
    dk_range_markers_view v = marks_window(0, MARKS_FRAMES, 36000, 12000, DK_RANGE_START);
    dk_range_markers_draw(&box.canvas, &v, 0);
}

/* the markers of a loop: START at the top, the loop start (active) and END at the foot with the rail between them, over full-scale audio */
static void range_markers_loop(const dk_canvas *c)
{
    dk_sub_canvas box = dk_story_waveform_box(c);
    uint32_t loop = 24000;
    dk_range_markers_view v = marks_window(0, MARKS_FRAMES, 12000, 40000, DK_RANGE_LOOP);
    v.loop_frame = &loop;
    marks_under(&box.canvas, 0, MARKS_FRAMES);
    dk_range_markers_draw(&box.canvas, &v, 0);
}
/* the loop start and END outside the window on the same side: one arrow */
static void range_markers_loop_outside(const dk_canvas *c)
{
    dk_sub_canvas box = dk_story_waveform_box(c);
    uint32_t loop = 40000;
    dk_range_markers_view v = marks_window(0, 20000, 5000, 46000, DK_RANGE_START);
    v.loop_frame = &loop;
    marks_under(&box.canvas, 0, 20000);
    dk_range_markers_draw(&box.canvas, &v, 0);
}
/* END before the loop start: the two triangles turn outwards, no rail */
static void range_markers_loop_crossed(const dk_canvas *c)
{
    dk_sub_canvas box = dk_story_waveform_box(c);
    uint32_t loop = 36000;
    dk_range_markers_view v = marks_window(0, MARKS_FRAMES, 4800, 12000, DK_RANGE_LOOP);
    v.loop_frame = &loop;
    dk_range_markers_draw(&box.canvas, &v, 0);
}

static const dk_story range_markers_stories[] = {
    {"range-markers-loop", range_markers_loop, 0,
     "a loop: START on top, the loop start (active) and END at the foot, the rail from the loop start to END",
     DK_STORY_PAGE},
    {"range-markers-loop-outside", range_markers_loop_outside, 0,
     "the loop start and END right of the window: one arrow for both", DK_STORY_PAGE},
    {"range-markers-loop-crossed", range_markers_loop_crossed, 0,
     "END before the loop start: no rail", DK_STORY_PAGE},
    {"range-markers-showcase", range_markers_showcase, 0,
     "START (active: solid line, triangle on top), END (dotted line, triangle at the foot) and the rail between them",
     DK_STORY_PAGE},
    {"range-markers-end-active", range_markers_end_active, 0,
     "END is the active marker: its line is solid, START's dotted", DK_STORY_PAGE},
    {"range-markers-loud", range_markers_loud, 0,
     "both markers over full-scale audio: lines, triangles and rail read on it", DK_STORY_PAGE},
    {"range-markers-arrows", range_markers_arrows, 0,
     "both markers outside the window over full-scale audio: an arrow at each side, START's on top, END's below",
     DK_STORY_PAGE},
    {"range-markers-edges", range_markers_edges, 0,
     "START and END on the two edges of the window: the triangles turn inwards", DK_STORY_PAGE},
    {"range-markers-crossed", range_markers_crossed, 0, "END before START: both markers, no rail",
     DK_STORY_PAGE},
};

const dk_story *dk_stories_widgets_range_markers(unsigned *count)
{
    *count = (unsigned)(sizeof range_markers_stories / sizeof range_markers_stories[0]);
    return range_markers_stories;
}
