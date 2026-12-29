/* The waveform stories' shared fixture (stories.h): the plot box and the test overview that the contract stories of the waveform component and of the peaks, range markers and playhead widgets
   draw. One file, compiled into each viewer section that has such a story (tools/nx/check-stories.mjs), so a section needs no other section's contract file. */
#include <dk/ui/ui.h>
#include "stories.h"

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
