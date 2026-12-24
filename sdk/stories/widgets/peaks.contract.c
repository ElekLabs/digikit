/* The contract story of the peaks (<dk/ui/widgets/peaks.h>): the one story that runs on the device viewer (tests/fixtures/modules/design-stories), so it stands in its own file. */
#include <dk/ui/ui.h>
#include "../stories.h"

/* the whole sample from its overview */
static void peaks_contract(const dk_canvas *c)
{
    static dk_sample_peak overview[DK_STORY_WAVE_BINS];
    dk_sub_canvas box = dk_story_waveform_box(c);
    dk_peaks_view v = dk_peaks_view_make();
    dk_story_waveform_peaks(overview, 0);
    v.frames = 48000;
    v.window.span = 48000;
    v.window.columns = 95;
    v.overview = overview;
    v.bins = DK_STORY_WAVE_BINS;
    dk_peaks_draw(&box.canvas, &v, 0);
}

static const dk_story peaks_contract_stories[] = {
    {"peaks-contract", peaks_contract, "peaks",
     "the whole sample from its overview: one vertical line for each column", DK_STORY_PAGE},
};

const dk_story *dk_stories_widgets_peaks_contract(unsigned *count)
{
    *count = (unsigned)(sizeof peaks_contract_stories / sizeof peaks_contract_stories[0]);
    return peaks_contract_stories;
}
