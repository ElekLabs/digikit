/* Stories of the playhead widget (<dk/ui/widgets/playhead.h>). */
#include <dk/ui/ui.h>
#include "../stories.h"

enum { HEAD_FRAMES = 48000, HEAD_COLS = 95 };

static dk_frame_window head_whole(void)
{
    dk_frame_window w = {0, HEAD_FRAMES, HEAD_COLS};
    return w;
}
/* full-scale audio under the line */
static void head_under(const dk_canvas *box, const dk_frame_window *w, int loud)
{
    static dk_sample_peak overview[DK_STORY_WAVE_BINS];
    dk_peaks_view p = dk_peaks_view_make();
    dk_story_waveform_peaks(overview, loud);
    p.frames = HEAD_FRAMES;
    p.window = *w;
    p.overview = overview;
    p.bins = DK_STORY_WAVE_BINS;
    dk_peaks_draw(box, &p, 0);
}

/* over a waveform: the column is inverted, dark where the waveform is lit and lit where it is clear */
static void playhead_showcase(const dk_canvas *c)
{
    dk_sub_canvas box = dk_story_waveform_box(c);
    dk_frame_window w = head_whole();
    head_under(&box.canvas, &w, 0);
    dk_playhead_draw(&box.canvas, &w, 24000, 0);
}
/* over empty space it is a lit line */
static void playhead_empty(const dk_canvas *c)
{
    dk_sub_canvas box = dk_story_waveform_box(c);
    dk_frame_window w = head_whole();
    dk_playhead_draw(&box.canvas, &w, 24000, 0);
}
/* over full-scale audio: a dark line in a lit block */
static void playhead_loud(const dk_canvas *c)
{
    dk_sub_canvas box = dk_story_waveform_box(c);
    dk_frame_window w = head_whole();
    head_under(&box.canvas, &w, 1);
    dk_playhead_draw(&box.canvas, &w, 24000, 0);
}
/* several voices: one call for each */
static void playhead_voices(const dk_canvas *c)
{
    dk_sub_canvas box = dk_story_waveform_box(c);
    dk_frame_window w = head_whole();
    head_under(&box.canvas, &w, 0);
    dk_playhead_draw(&box.canvas, &w, 9000, 0);
    dk_playhead_draw(&box.canvas, &w, 24000, 0);
    dk_playhead_draw(&box.canvas, &w, 41000, 0);
}
/* a frame outside the window is not drawn */
static void playhead_outside(const dk_canvas *c)
{
    dk_sub_canvas box = dk_story_waveform_box(c);
    dk_frame_window w = {10000, 30000, HEAD_COLS};
    head_under(&box.canvas, &w, 0);
    dk_playhead_draw(&box.canvas, &w, 2000, 0);
}
/* the last frame of the window is its last column */
static void playhead_last(const dk_canvas *c)
{
    dk_sub_canvas box = dk_story_waveform_box(c);
    dk_frame_window w = head_whole();
    head_under(&box.canvas, &w, 0);
    dk_playhead_draw(&box.canvas, &w, HEAD_FRAMES, 0);
}

static const dk_story playhead_stories[] = {
    {"playhead-showcase", playhead_showcase, 0,
     "over a waveform: one inverted column over the full height, dark on the peaks and lit on clear space",
     DK_STORY_PAGE},
    {"playhead-empty", playhead_empty, 0, "over empty space: a lit line, nothing cleared round it",
     DK_STORY_PAGE},
    {"playhead-loud", playhead_loud, 0, "over full-scale audio: a dark line in the lit block",
     DK_STORY_PAGE},
    {"playhead-voices", playhead_voices, 0, "three voices: one call for each", DK_STORY_PAGE},
    {"playhead-outside", playhead_outside, 0, "a frame before the window is not drawn",
     DK_STORY_PAGE},
    {"playhead-last", playhead_last, 0, "the last frame of the window is its last column",
     DK_STORY_PAGE},
};

const dk_story *dk_stories_widgets_playhead(unsigned *count)
{
    *count = (unsigned)(sizeof playhead_stories / sizeof playhead_stories[0]);
    return playhead_stories;
}
