/* The contract story of the playhead (<dk/ui/widgets/playhead.h>): the one story that runs on the device viewer (tests/fixtures/modules/design-stories), so it stands in its own file. */
#include <dk/ui/ui.h>
#include "../stories.h"

/* a line at the middle of a waveform */
static void playhead_contract(const dk_canvas *c)
{
    static dk_sample_peak overview[DK_STORY_WAVE_BINS];
    dk_sub_canvas box = dk_story_waveform_box(c);
    dk_frame_window w = {0, 48000, 95};
    dk_peaks_view p = dk_peaks_view_make();
    dk_story_waveform_peaks(overview, 0);
    p.frames = 48000;
    p.window = w;
    p.overview = overview;
    p.bins = DK_STORY_WAVE_BINS;
    dk_peaks_draw(&box.canvas, &p, 0);
    dk_playhead_draw(&box.canvas, &w, 24000, 0);
}

static const dk_story playhead_contract_stories[] = {
    {"playhead-contract", playhead_contract, "playhead",
     "a waveform with the playhead at its middle: one inverted column over the full height",
     DK_STORY_PAGE},
};

const dk_story *dk_stories_widgets_playhead_contract(unsigned *count)
{
    *count = (unsigned)(sizeof playhead_contract_stories / sizeof playhead_contract_stories[0]);
    return playhead_contract_stories;
}
