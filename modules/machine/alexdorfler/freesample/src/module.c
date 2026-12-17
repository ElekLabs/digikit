/* The machine of alexdorfler/freesample: the sample part of a classic groovebox, in its ranges. It plays the sample its track's own sample slot
   selects (knob D of the stock SRC page, from the project's pool) with PITCH (the original's table), START POINT, REVERSE and GLIDE on knobs
   B C E F; A stays the stock TUNE and H the stock LEV (the part's LEVEL). A second page follows the knob page: the waveform of that sample
   with its START POINT and a ZOOM, PITCH, and STRT, REV and GLID along the bottom.
   The parameter words are those of src/freesample.h; the DSP is src/dsp/freesample.s. */
#include <dk/core/module.h>
#include <dk/gen/imports/samples.h>
#include <dk/gen/machine.h>
#include <dk/gen/page_consts.h>
#include <dk/platform/param.h>
#include <dk/platform/ui.h>
#include <dk/page/page.h>
#include <dk/sample/view.h>
#include <dk_glyphs.h>
#include "freesample.h"
#include "module_ids.h"

static unsigned unit(int32_t raw)
{
    unsigned v = raw <= 0 ? 0 : (unsigned)raw >> 8;
    return v > 127 ? 127 : v;
}

/* A signed number, right of x: "-63" .. "63". */
static void number(const dk_page_canvas_v1 *c, int x, int y, int v)
{
    char text[5];
    unsigned at = 0, a = (unsigned)(v < 0 ? -v : v);
    if (v < 0)
        text[at++] = '-';
    if (a >= 100)
        text[at++] = (char)('0' + a / 100);
    if (a >= 10)
        text[at++] = (char)('0' + a / 10 % 10);
    text[at++] = (char)('0' + a % 10);
    text[at] = 0;
    c->text(x, y, text);
}

/* Page 2: the waveform of the sample the track's own slot selects (knob D of page 1), read from the card in the background
   (dk_sample_stock_peaks_window), with the START POINT mark; ZOOM on knob B (2^(z/8), one detent a step, up to one frame per column),
   PITCH on C, STRT, REV and GLID on E, F and G. A zoom keeps START where it is on the screen; a turned START pans it into sight. */
#define PLOT_LEFT 0
#define PLOT_RIGHT 98
#define PLOT_WIDTH (PLOT_RIGHT - PLOT_LEFT + 1)
#define ZOOM_STEPS_MAX 128 /* 16 doublings */
#define ZOOM_CONTROL 0     /* the local control on knob B */

static int32_t zoom_step[16];
static uint32_t view_first[16], view_span[16], view_frames[16], view_token[16], seen_start[16];
/* The last window that came back (one for every track: the service keeps one window): drawn, rescaled, until the asked one is ready. */
static dk_sample_peak shown[PLOT_WIDTH], asked[PLOT_WIDTH];
static uint32_t shown_token, shown_first, shown_span;
static unsigned shown_cols;

static uint32_t fraction(uint32_t value, uint32_t n, uint32_t d)
{
    return dk_sample_view_fraction(value, n, d);
}

/* Q8 ratio of zoom step z: 2^(z/8). */
static unsigned zoom_ratio(unsigned z)
{
    static const uint16_t eighth[8] = {256, 279, 304, 332, 362, 395, 431, 470};
    return (unsigned)eighth[z % 8] << (z / 8);
}

/* "x" and the ratio: one decimal below 10 (x1.4), none from 10 (x512). */
static void zoom_text(const dk_page_canvas_v1 *c, int x, int y, unsigned ratio)
{
    char text[7];
    unsigned at = 0, tenths = (ratio * 10u + 128u) / 256u;
    text[at++] = 'x';
    if (tenths < 100) {
        text[at++] = (char)('0' + tenths / 10);
        text[at++] = '.';
        text[at++] = (char)('0' + tenths % 10);
    } else {
        unsigned v = (ratio + 128u) / 256u, d = 10000;
        if (v > 99999)
            v = 99999;
        while (d > v)
            d /= 10;
        for (; d; d /= 10)
            text[at++] = (char)('0' + v / d % 10);
    }
    text[at] = 0;
    c->text(x, y, text);
}

static void sample_draw(void *arg, const dk_page_frame *f)
{
    const dk_page_canvas_v1 *c = &f->canvas;
    unsigned start, t;
    dk_sample_info info;
    (void)arg;
    if (f->version != 1 || f->size < sizeof(*f) || f->track >= 16 || f->word_count < FSMP_P_COUNT)
        return;
    t = f->track;
    start = unit(f->word_values[FSMP_P_START]);
    int have = dk_sample_stock_info(t, &info) == 0 && info.frames > 0;
    uint32_t frames = have ? info.frames : 127; /* no sample: the line and the mark over a normalized region */
    unsigned ratio = zoom_ratio((unsigned)zoom_step[t]);
    uint32_t least = frames < PLOT_WIDTH ? frames : PLOT_WIDTH;
    uint32_t cap = fraction(frames, DK_SAMPLE_ZOOM_ONE, least); /* at most one frame per column */
    if (ratio > cap)
        ratio = cap;
    uint32_t start_frame = fraction(frames, start << 8, 32512); /* the DSP's mapping */
    if (start_frame > frames)
        start_frame = frames;
    uint32_t first, span;
    dk_sample_view_viewport(frames, 0, ratio, PLOT_WIDTH, &first, &span); /* the span only */
    uint32_t token = have ? info.token : 0;
    if (view_frames[t] != frames || view_token[t] != token) {
        view_first[t] = 0;
        view_span[t] = frames;
    }
    if (view_span[t] != span)
        view_first[t] = dk_sample_view_zoom(frames, view_first[t], view_span[t], span, start_frame);
    if (seen_start[t] != start + 1u) {
        if (seen_start[t])
            view_first[t] = dk_sample_view_follow(frames, view_first[t], span, start_frame);
        seen_start[t] = start + 1u;
    }
    view_frames[t] = frames;
    view_token[t] = token;
    view_span[t] = span;
    first = span >= frames ? 0 : view_first[t];

    const dk_sample_peak *columns = 0, *prev = 0;
    unsigned ncols = 0;
    if (have) {
        int32_t r = dk_sample_stock_peaks_window(t, info.token, first, span, PLOT_WIDTH, asked,
                                                 sizeof(asked));
        if (r == (int32_t)PLOT_WIDTH) {
            for (unsigned i = 0; i < PLOT_WIDTH; i++)
                shown[i] = asked[i];
            shown_token = info.token;
            shown_first = first;
            shown_span = span;
            shown_cols = PLOT_WIDTH;
            columns = shown;
            ncols = PLOT_WIDTH;
        } else if (shown_cols && shown_token == info.token) {
            prev = shown;
        }
    }
    dk_sample_view_rect plot = {PLOT_LEFT, 9, PLOT_RIGHT, 38};
    dk_sample_view_draw_detail(c, plot, frames, first, span, 0, 0, columns, ncols, prev,
                               shown_first, shown_span, prev ? shown_cols : 0, start_frame,
                               frames, 2048);
    if (!have)
        c->text(36, 27, "NO SAMPLE");
    zoom_text(c, 26, 6, ratio);
    c->text(52, 6, "P");
    number(c, 57, 6, (int)unit(f->word_values[FSMP_P_PITCH]) - 64);
    c->text(5, 52, "STRT");
    number(c, 8, 46, (int)start);
    c->text(30, 52, "REV");
    c->text(31, 46, unit(f->word_values[FSMP_P_REV]) ? "ON" : "OFF");
    c->text(55, 52, "GLID");
    number(c, 58, 46, (int)unit(f->word_values[FSMP_P_GLIDE]));
}

/* ZOOM: the turns of knob B on page 2. */
static void sample_event(void *arg, const dk_page_event *event)
{
    (void)arg;
    if (event->version != 1 || event->size < sizeof(*event) || event->track >= 16 ||
        event->control != ZOOM_CONTROL)
        return;
    int32_t d = event->delta, z;
    if (d < -16)
        d = -16;
    if (d > 16)
        d = 16;
    z = zoom_step[event->track] + d;
    zoom_step[event->track] = z < 0 ? 0 : z > ZOOM_STEPS_MAX ? ZOOM_STEPS_MAX : z;
}

/* The presets: ways to play the track's sample. A click on PTCH lists them, YES sets the four controls (units, in the order of
   FSMP_P_*). The slot, TUNE and LEV stay as they are. */
typedef struct preset {
    const char *name;
    uint8_t value[FSMP_P_COUNT];
} preset;
static const preset presets[] = {
    {"NORMAL", {64, 0, 0, 0}},
    {"OCTAVE DOWN", {25, 0, 0, 0}},
    {"TWO OCT DOWN", {1, 0, 0, 0}},
    {"OCTAVE UP", {103, 0, 0, 0}},
    {"FIFTH UP", {88, 0, 0, 0}},
    {"FOURTH DOWN", {46, 0, 0, 0}},
    {"CHIPMUNK", {127, 0, 0, 0}},
    {"REVERSE", {64, 0, 1, 0}},
    {"REVERSE DOWN", {25, 0, 1, 0}},
    {"REVERSE HALF", {64, 64, 1, 0}},
    {"SKIP ATTACK", {64, 8, 0, 0}},
    {"MID START", {64, 64, 0, 0}},
    {"TAIL ONLY", {64, 100, 0, 0}},
    {"SLIDE", {64, 0, 0, 40}},
    {"SLOW SLIDE", {64, 0, 0, 90}},
    {"SLIDE BASS", {25, 0, 0, 50}},
    {"MINOR THIRD UP", {76, 0, 0, 0}},
    {"MAJOR THIRD UP", {79, 0, 0, 0}},
    {"FOURTH UP", {82, 0, 0, 0}},
    {"FIFTH DOWN", {40, 0, 0, 0}},
    {"OCT FIFTH UP", {117, 0, 0, 0}},
    {"SLIGHT SHARP", {65, 0, 0, 0}},
    {"SEMITONE DOWN", {58, 0, 0, 0}},
    {"REVERSE UP", {103, 0, 1, 0}},
    {"REVERSE SHORT", {64, 96, 1, 0}},
    {"REVERSE SLIDE", {64, 0, 1, 40}},
    {"QUARTER START", {64, 32, 0, 0}},
    {"MID DOWN", {25, 64, 0, 0}},
    {"TAIL DOWN", {25, 100, 0, 0}},
    {"FAST SLIDE", {64, 0, 0, 15}},
    {"SLIDE HIGH", {103, 0, 0, 40}},
    {"SUB SLIDE", {1, 0, 0, 30}}};
#define FSMP_PRESETS (int32_t)(sizeof presets / sizeof presets[0])
static const char *preset_names[FSMP_PRESETS];
static dk_ui *g_ui;
static uint32_t click_track;
static int32_t last_preset;

static void preset_pick(void *arg, int32_t index)
{
    (void)arg;
    if (index < 0 || index >= FSMP_PRESETS)
        return;
    last_preset = index;
    for (uint32_t w = 0; w < FSMP_P_COUNT; w++)
        dk_machine_param_set(click_track, w, (int32_t)presets[index].value[w] << 8);
    dk_ui_toast(g_ui, presets[index].name);
}

static void pitch_click(void *arg, uint32_t track)
{
    (void)arg;
    click_track = track;
    dk_ui_choice_at(g_ui, "FREESAMPLE PRESET", preset_names, FSMP_PRESETS, last_preset, preset_pick, 0);
}

static int32_t init(dk_module_ctx *ctx)
{
    dk_machine *m = dk_machine_add(ctx, DK_MACHINE_ID_FREESAMPLE, "Freesample", "FSMP");
    dk_machine_show_sample_slot(m);
    dk_page *p = dk_machine_add_page(m, "Freesample", "FSMP");
    /* DK_ROW_FADER: a fader is an LFO destination on the MOD page, the plain encoder is not (finding 196) */
    dk_param *pitch = dk_machine_page_add_param(p, "Pitch", "PTCH", FSMP_D_PITCH);
    dk_machine_param_set_row(pitch, DK_ROW_FADER);
    dk_machine_param_set_range(pitch, 1, 127);
    dk_machine_param_on_click(pitch, pitch_click, 0); /* a click lists the presets */
    dk_param *start = dk_machine_page_add_param(p, "Start", "STRT", FSMP_D_START);
    dk_machine_param_set_row(start, DK_ROW_FADER);
    dk_machine_param_set_glyph(start, &dk_glyph_play_start_knob);
    dk_param *rev = dk_machine_page_add_param(p, "Reverse", "REV", FSMP_D_REV);
    dk_machine_param_set_row(rev, DK_ROW_FADER);
    dk_machine_param_set_range(rev, 0, 1);
    dk_machine_param_set_row(rev, DK_ROW_ONOFF);
    dk_param *glide = dk_machine_page_add_param(p, "Glide", "GLID", FSMP_D_GLIDE);
    dk_machine_param_set_row(glide, DK_ROW_FADER);

    /* Page 2, after the knob page: ZOOM B, PITCH C, STRT E, REV F, GLID G; the slot is the stock knob D of page 1. */
    dk_page *view = dk_machine_add_page(m, "Freesample WAVE", "FSMP");
    dk_machine_page_set_canvas(view, 0, sample_draw, sample_event, 0);
    dk_machine_page_bind_local(view, ZOOM_CONTROL, 1);
    dk_machine_page_bind(view, pitch, 2);
    dk_machine_page_bind(view, start, 4);
    dk_machine_page_bind(view, rev, 5);
    dk_machine_page_bind(view, glide, 6);
    /* the DSP reads the track's entry of the stock-slot table: the samples service fills it (no table of the module's own) */
    (void)dk_sample_stock_open(ctx);
    for (int32_t i = 0; i < FSMP_PRESETS; i++)
        preset_names[i] = presets[i].name;
    /* without core/ui a click on PTCH does nothing: the machine plays as before */
    if (dk_ui_open(ctx, &g_ui) != DK_OK)
        g_ui = 0;
    return DK_OK;
}

static void fini(dk_module_ctx *ctx)
{
    (void)ctx;
    g_ui = 0;
}

const dk_module_def dk_module = {.init = init, .fini = fini};
