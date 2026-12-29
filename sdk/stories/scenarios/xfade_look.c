/* PROTOTYPE (lane/xfade-look, never merged): the SHOT waveform page with a fake XFD. One story, its state from the environment
   (XL_*), so that a script renders every state. The page is SHOT's own source; the sample, the pool and the playhead are fakes. */
#include <dk/ui/ui.h>
#include <stdlib.h>
#include <string.h>
#include "../stories.h"
#include "../../../modules/machine/digikit/shot/src/pages.c"
#include "../../../modules/machine/digikit/shot/src/sample_view.c"

sample_view shot_samples;
enum { XL_FRAMES = 48000 };

/* a hit with a sharp attack, its decay, a sustained tone and a release, and a second softer hit before the end */
static int32_t xl_amp(uint32_t f)
{
    int32_t a;
    if (f < 1500)
        a = 500;
    else if (f < 1900)
        a = 500 + (int32_t)(f - 1500) * 75;
    else if (f < 11000)
        a = 30500 - (int32_t)(f - 1900) * 2;
    else if (f < 39000)
        a = 12300 + (int32_t)((f / 700) % 5) * 700 - (int32_t)((f - 11000) / 14);
    else if (f < 40000)
        a = 10500 + (int32_t)(f - 39000) * 12;
    else
        a = 22500 - (int32_t)(f - 40000) * 14 / 5;
    if (a < 400)
        a = 400;
    return a - a * (int32_t)((f * 2654435761u >> 20) % 100) / 450; /* grain */
}

static void xl_peaks(dk_sample_peak *out, unsigned columns, uint32_t first, uint32_t span)
{
    for (unsigned k = 0; k < columns; k++) {
        uint32_t a = first + (uint32_t)((uint64_t)span * k / columns);
        uint32_t b = first + (uint32_t)((uint64_t)span * (k + 1) / columns);
        int32_t top = 0;
        for (uint32_t f = a; f <= b && f < XL_FRAMES; f += 1 + (b - a) / 64)
            if (xl_amp(f) > top)
                top = xl_amp(f);
        out[k].min = (int16_t)-top;
        out[k].max = (int16_t)(top * 7 / 8);
    }
}

int32_t dk_sample_pool_status(dk_sample_pool *p, uint32_t i)
{
    (void)p, (void)i;
    return DK_SAMPLE_READY;
}
int32_t dk_sample_pool_info(dk_sample_pool *p, uint32_t i, void *out)
{
    (void)p, (void)i;
    dk_sample_info info = {XL_FRAMES, 48000, 1, 1};
    memcpy(out, &info, sizeof info);
    return 0;
}
int32_t dk_sample_pool_peaks(dk_sample_pool *p, uint32_t i, uint32_t token, void *out, uint32_t cap)
{
    (void)p, (void)i, (void)token, (void)cap;
    xl_peaks(out, DK_SAMPLE_PEAK_BINS, 0, XL_FRAMES);
    return DK_SAMPLE_PEAK_BINS;
}
int32_t dk_sample_pool_peaks_window(dk_sample_pool *p, uint32_t i, uint32_t token, uint32_t first,
                                    uint32_t frames, uint32_t columns, void *out, uint32_t cap)
{
    (void)p, (void)i, (void)token, (void)cap;
    xl_peaks(out, columns, first, frames);
    return (int32_t)columns;
}
int32_t dk_playhead_position(uint32_t track, uint32_t *frame, uint32_t *slot)
{
    (void)track, (void)frame, (void)slot;
    return 0;
}
int32_t dk_machine_page_set_turn_scale(uint32_t slot, uint32_t raw_per_step)
{
    (void)slot, (void)raw_per_step;
    return 0;
}

static int xl_env(const char *name, int otherwise)
{
    const char *value = getenv(name);
    return value ? atoi(value) : otherwise;
}

static void xfade_look_live(const dk_canvas *c)
{
    dk_page_state f;
    int32_t words[SHOT_P_COUNT] = {0};
    int start = xl_env("XL_START", 40), end = xl_env("XL_END", 96), zoom = xl_env("XL_ZOOM", 0);
    int at_end = xl_env("XL_AT_END", 0);
    memset(&f, 0, sizeof f);
    f.version = 1;
    f.size = sizeof f;
    f.word_count = SHOT_P_COUNT;
    words[SHOT_P_START] = start << 8;
    words[SHOT_P_END] = (end << 8) - (at_end ? 16 : 0);
    words[SHOT_P_PLAY] = xl_env("XL_PLAY", 2) << 8;
    words[SHOT_P_PITCH] = 64 << 8;
    memcpy(f.word_values, words, sizeof words);
    shot_look_xfd = (uint32_t)xl_env("XL_XFD", 0);
    shot_look_turning = (uint32_t)xl_env("XL_TURN", 0);
    shot_look_variant = xl_env("XL_VARIANT", 0);
    sample_view_init(&shot_samples, (dk_sample_pool *)&shot_samples);
    shot_range_init();
    left_range[0] = 1;
    shot_range_draw(c, &f);
    if (at_end) { /* a turn of END makes it the active marker */
        f.word_values[SHOT_P_END] = end << 8;
        shot_range_draw(c, &f);
    }
    for (; zoom > 0; zoom--) {
        dk_sample_viewport_zoom(&viewport[0], 1);
        shot_range_draw(c, &f);
    }
    c->fill_rect(c, 0, 0, (int32_t)c->width - 1, (int32_t)c->height - 1, 0);
    shot_range_draw(c, &f);
}

static const dk_story xfade_look_stories[] = {
    {"xfade-look-live", xfade_look_live, 0, "prototype", DK_STORY_PAGE},
};

const dk_story *dk_stories_scenarios_xfade_look(unsigned *count)
{
    *count = 1;
    return xfade_look_stories;
}
