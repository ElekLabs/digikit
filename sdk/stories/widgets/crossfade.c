/* PROTOTYPE (lane/xfade-look): the waveform component alone with a crossfade. XL_VARIANT picks the look. */
#include <dk/ui/ui.h>
#include <stdlib.h>
#include "../stories.h"

static void crossfade_showcase(const dk_canvas *c)
{
    static dk_sample_peak peaks[DK_STORY_WAVE_BINS];
    const char *look = getenv("XL_VARIANT");
    dk_sub_canvas box = dk_story_waveform_box(c);
    dk_waveform_view v = dk_waveform_view_make();
    dk_crossfade_view fade = {{0, 48000, 95}, 6000, 14000, 28000,
                              36000,          0,    0,     look ? atoi(look) : 0};
    dk_story_waveform_peaks(peaks, 0);
    v.status = DK_WAVEFORM_READY;
    v.frames = 48000;
    v.window = fade.window;
    v.start_frame = fade.in_end;
    v.end_frame = fade.out_end;
    v.overview = peaks;
    v.bins = DK_STORY_WAVE_BINS;
    v.fade = &fade;
    dk_waveform_draw(&box.canvas, &v, 0);
    if (fade.look == 2) {
        dk_sub_canvas above = dk_canvas_sub(c, box.x, box.y - 6, 95, 5);
        dk_crossfade_wedges_draw(&above.canvas, &fade);
    }
}

static const dk_story crossfade_stories[] = {
    {"crossfade-showcase", crossfade_showcase, 0, "a waveform with a loop crossfade",
     DK_STORY_PAGE},
};

const dk_story *dk_stories_widgets_crossfade(unsigned *count)
{
    *count = 1;
    return crossfade_stories;
}
