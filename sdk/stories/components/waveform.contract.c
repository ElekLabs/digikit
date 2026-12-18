/* The contract story of the waveform (<dk/ui/components/waveform.h>): the one story that runs on the device viewer (tests/fixtures/modules/design-stories), so it stands in its own file with the
   helpers its other stories use (stories.h). */
#include <dk/ui/ui.h>
#include "../stories.h"

/* the plot box of every waveform story: 95 x 31, the size of the SHOT page's plot, centred on the page */
dk_sub_canvas dk_story_waveform_box(const dk_canvas *c)
{
    return dk_layout_inset(c, 2, 11, 2, 11);
}

/* a deterministic overview: a rising and falling burst; `loud` is full scale in every bin */
void dk_story_waveform_peaks(dk_sample_peak out[DK_STORY_WAVE_BINS], int loud)
{
    for (unsigned i = 0; i < DK_STORY_WAVE_BINS; i++) {
        unsigned t = i % 128, tri = t < 64 ? t : 128 - t;
        int32_t amp = loud ? 32767 : 4000 + (int32_t)tri * 400;
        out[i].min = (int16_t)-amp;
        out[i].max = (int16_t)(loud ? amp : amp * 7 / 8);
    }
}

/* the whole sample: START at a tenth, END at nine tenths, START active */
static void waveform_contract(const dk_canvas *c)
{
    static dk_sample_peak peaks[DK_STORY_WAVE_BINS];
    dk_sub_canvas box = dk_story_waveform_box(c);
    dk_waveform_view v = {0};
    dk_story_waveform_peaks(peaks, 0);
    v.status = DK_WAVEFORM_READY;
    v.frames = 48000;
    v.window.span = 48000;
    v.window.columns = 95;
    v.start_frame = 4800;
    v.end_frame = 43200;
    v.overview = peaks;
    v.bins = DK_STORY_WAVE_BINS;
    dk_waveform_draw(&box.canvas, &v, 0);
}

static const dk_story waveform_contract_stories[] = {
    {"waveform-contract", waveform_contract, "waveform",
     "the whole sample: the peaks, START (active, solid line, flag on top) and END (dotted line, flag below) and the rail between them",
     DK_STORY_PAGE},
};

const dk_story *dk_stories_components_waveform_contract(unsigned *count)
{
    *count = (unsigned)(sizeof waveform_contract_stories / sizeof waveform_contract_stories[0]);
    return waveform_contract_stories;
}
