/* PROTOTYPE (lane/xfade-look, never merged): the SHOT waveform page with a fake XFD. One story, its state from the environment
   (XL_*), so that a script renders every state. The page is SHOT's own source; the sample, the pool and the playhead are fakes. */
#include <dk/ui/ui.h>
#include <stdlib.h>
#include <string.h>
#include "../script.h"
#include "../stories.h"
#include "../../../modules/machine/digikit/shot/src/pages.c"
#include "../../../modules/machine/digikit/shot/src/sample_view.c"

sample_view shot_samples;
enum { XL_FRAMES = 48000 };

/* a hit with a sharp attack, its decay, a sustained tone and a release, and a second softer hit before the end */
static int xl_env(const char *name, int otherwise)
{
    const char *value = getenv(name);
    return value ? atoi(value) : otherwise;
}

/* sample 1: a pad, steady with a slow swell, sounding up to its release; sample 2: a drum loop */
static int32_t xl_amp(uint32_t f)
{
    uint32_t noise = (f * 2654435761u >> 17) % 1000;
    int32_t a;
    if (xl_env("XL_SAMPLE", 1) == 1) {
        static const int32_t at[][2] = {
            {0, 2000},      {4000, 19000},  {9000, 27000},  {15000, 20000}, {21000, 29000},
            {27000, 22000}, {33000, 30000}, {39000, 23000}, {44000, 25000}, {48000, 3000}};
        a = 2000;
        for (unsigned i = 1; i < sizeof at / sizeof at[0]; i++)
            if (f < (uint32_t)at[i][0]) {
                a = at[i - 1][1] +
                    (int32_t)((int64_t)(at[i][1] - at[i - 1][1]) * (int32_t)(f - at[i - 1][0]) /
                              (at[i][0] - at[i - 1][0]));
                break;
            }
        return a - a * (int32_t)(noise % 100) / 700;
    }
    uint32_t beat = f / 6000, in = f % 6000;
    a = (beat % 4 == 0   ? 31000
         : beat % 2 == 0 ? 27000
                         : 21000) -
        (int32_t)(in * (beat % 2 ? 5u : 4u));
    if (in > 3000 && in < 4500) /* a hat between the beats */
        a = 17000 - (int32_t)(in - 3000) * 8;
    if (a < 4000)
        a = 4000;
    return a - a * (int32_t)noise / 2200;
}

static void xl_peaks(dk_sample_peak *out, unsigned columns, uint32_t first, uint32_t span)
{
    for (unsigned k = 0; k < columns; k++) {
        uint32_t a = first + (uint32_t)((uint64_t)span * k / columns);
        uint32_t b = first + (uint32_t)((uint64_t)span * (k + 1) / columns);
        int32_t top = 0;
        for (uint32_t f = a; f <= b && f < XL_FRAMES; f += 1 + (b - a) / 256)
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

/* page 1: the stock grid with SHOT's knob pictures (bottom row START, LOOP, XFD, END), then SHOT's own overlay over A, B and D */
static void xl_page_one(const dk_canvas *c, const dk_page_state *f, int turning)
{
    static char value[8];
    dk_param_cell cells[8];
    cells[0] = dk_param_cell_make("TUNE", dk_story_glyph("widget/tune"), 64, 0, 127);
    cells[1] = dk_param_cell_make("PLAY", dk_story_glyph("widget/knob"), 2, 0, 3);
    cells[2] = dk_param_cell_make(0, 0, 0, 0, 127);
    cells[3] = dk_param_cell_make("SMP", dk_story_glyph("widget/knob"), 0, 0, 127);
    cells[4] = dk_param_cell_make("START", dk_story_glyph("play/start-knob"),
                                  f->word_values[SHOT_P_START] >> 8, 0, 127);
    cells[5] =
        dk_param_cell_make("LOOP", dk_story_glyph("play/loop-knob"), (int)shot_look_loop, 0, 127);
    cells[6] =
        dk_param_cell_make("XFD", dk_story_glyph("play/crossfade"), (int)shot_look_xfd, 0, 127);
    cells[7] = dk_param_cell_make("END", dk_story_glyph("play/end-knob"),
                                  f->word_values[SHOT_P_END] >> 8, 0, 127);
    cells[2].state = DK_CELL_EMPTY;
    if (turning) { /* 1: XFD, 2: LOOP */
        int k = turning == 2 ? 5 : 6;
        dk_story_number_text(value, cells[k].value);
        cells[k].value_text = value;
        cells[k].selected = 1;
    }
    dk_param_page_draw(c, cells, 8, dk_story_glyph("widget/knob"), 0, 0);
    shot_controls_draw(c, f);
}

static void xfade_look_live(const dk_canvas *c)
{
    dk_page_state f;
    int32_t words[SHOT_P_COUNT] = {0};
    int start = xl_env("XL_START", 30), end = xl_env("XL_END", 100), zoom = xl_env("XL_ZOOM", 0);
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
    shot_look_loop = (uint32_t)xl_env("XL_LOOP", 58);
    shot_look_loop_turned = (uint32_t)xl_env("XL_LOOPTURN", 0);
    sample_view_init(&shot_samples, (dk_sample_pool *)&shot_samples);
    shot_range_init();
    if (xl_env("XL_PAGE", 2) == 1) {
        xl_page_one(c, &f, (int)(shot_look_loop_turned ? 2 : shot_look_turning));
        return;
    }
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
