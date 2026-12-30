/* The machine of alexdorfler/freesample, declared by tables: the sample part of a classic groovebox, in its ranges. It plays the sample its track's own sample slot
   selects (knob D of the stock SRC page, from the project's pool) with PITCH (the original's table), START POINT, REVERSE and GLIDE on knobs
   B C E F; A stays the stock TUNE and H the stock LEV (the part's LEVEL). A second page follows the knob page: the waveform of that sample
   with its START POINT and a ZOOM, PITCH, and STRT, REV and GLID along the bottom.
   The parameter words are those of src/freesample.h; the DSP is src/dsp/freesample.s. */
#include <dk/core/module.h>
#include <dk/page/gen/page_consts.h>
#include <dk/page/page.h>
#include <dk/page/preset_list.h>
#include <dk/platform/declaration.h>
#include <dk/platform/parameters.h>
#include <dk/platform/sub_canvas.h>
#include <dk/sample/frame_window.h>
#include <dk/sample/pool.h>
#include <dk/ui/components/waveform.h>
#include <dk/ui/controls/sample_viewport.h>
#include <dk_glyphs.h>
#include "freesample.h"

/* The samples service's stock-slot track table (the DSP's `_dv_strk_rec` record reads it): the track's own
   sample slot (knob D of the stock SRC page). No header of the current SDK declares these yet. */
int32_t dk_sample_stock_open(dk_module_ctx *ctx);
int32_t dk_sample_stock_info(uint32_t track, void *out);
int32_t dk_sample_stock_peaks_window(uint32_t track, uint32_t token, uint32_t first,
                                     uint32_t frames, uint32_t columns, void *out,
                                     uint32_t capacity);

static unsigned unit(int32_t raw)
{
    unsigned v = raw <= 0 ? 0 : (unsigned)raw >> 8;
    return v > 127 ? 127 : v;
}

/* A signed number, right of x: "-63" .. "63". */
static void number(const dk_canvas *c, int x, int y, int v)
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
    c->text(c, x, y, text);
}

/* Page 2: the waveform of the sample the track's own slot selects (knob D of page 1), read from the card in the background
   (dk_sample_stock_peaks_window), with the START POINT mark; ZOOM on knob B (2^(z/8), one detent a step, up to one frame per column),
   PITCH on C, STRT, REV and GLID on E, F and G. A zoom keeps START where it is on the screen; a turned START pans it into sight.
   The zoom and the scroll are the runtime's dk_sample_viewport (one state per track). */
#define PLOT_LEFT 0
#define PLOT_RIGHT 98
#define PLOT_WIDTH (PLOT_RIGHT - PLOT_LEFT + 1)
#define ZOOM_CONTROL 0 /* the local control on knob B */

static dk_sample_viewport viewports[16];
static uint32_t view_frames[16], view_token[16];
/* The last window that came back (one for every track: the service keeps one window): drawn, rescaled, until the asked one is ready. */
static dk_sample_peak shown[PLOT_WIDTH], asked[PLOT_WIDTH];
static uint32_t shown_token, shown_first, shown_span;
static unsigned shown_cols;

/* "x" and the ratio: one decimal below 10 (x1.4), none from 10 (x512). */
static void zoom_text(const dk_canvas *c, int x, int y, unsigned ratio)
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
    c->text(c, x, y, text);
}

static void sample_draw(void *arg, const dk_canvas *canvas, const dk_page_state *f)
{
    (void)arg;
    if (f->version != 1 || f->size < sizeof(*f) || f->track >= 16 || f->word_count < FSMP_P_COUNT)
        return;
    uint32_t t = f->track;
    unsigned start = unit(f->word_values[FSMP_P_START]);
    dk_sample_info info;
    int have = dk_sample_stock_info(t, &info) == 0 && info.frames > 0;
    uint32_t frames = have ? info.frames : 127; /* no sample: the line and the mark over a normalized region */
    uint32_t token = have ? info.token : 0;
    dk_sample_viewport *vp = &viewports[t];
    dk_sample_viewport_in in = {
        .frames = frames,
        .width = PLOT_WIDTH,
        .start_frame = dk_frame_window_frame_of_word(frames, start << 8), /* the DSP's mapping */
        .end_frame = frames - 1};
    dk_sample_viewport_out out;
    if (view_frames[t] != frames || view_token[t] != token) {
        /* a new sample: the viewport starts over on the whole sample, START active */
        dk_sample_viewport_init(vp);
        dk_sample_viewport_enter(vp, &in);
        view_frames[t] = frames;
        view_token[t] = token;
    }
    dk_sample_viewport_sync(vp, &in, &out);

    const dk_sample_peak *columns = 0, *prev = 0;
    unsigned ncols = 0;
    if (have) {
        int32_t r = dk_sample_stock_peaks_window(t, info.token, out.window.first, out.window.span,
                                                 PLOT_WIDTH, asked, sizeof(asked));
        if (r == (int32_t)PLOT_WIDTH) {
            for (unsigned i = 0; i < PLOT_WIDTH; i++)
                shown[i] = asked[i];
            shown_token = info.token;
            shown_first = out.window.first;
            shown_span = out.window.span;
            shown_cols = PLOT_WIDTH;
            columns = shown;
            ncols = PLOT_WIDTH;
        } else if (shown_cols && shown_token == info.token) {
            prev = shown;
        }
    }
    dk_sub_canvas box = dk_canvas_sub(canvas, PLOT_LEFT, 9, PLOT_WIDTH, 30);
    dk_waveform_view w = dk_waveform_view_make();
    w.status = !have    ? DK_WAVEFORM_EMPTY
               : ncols  ? DK_WAVEFORM_READY
                        : DK_WAVEFORM_NO_DETAIL;
    w.frames = frames;
    w.window = out.window;
    w.start_frame = in.start_frame;
    w.end_frame = in.end_frame;
    w.active = DK_RANGE_START;
    w.exact = columns;
    w.exact_cols = ncols;
    w.held = prev;
    w.held_first = shown_first;
    w.held_span = shown_span;
    w.held_cols = prev ? shown_cols : 0;
    dk_waveform_draw(&box.canvas, &w, 0);
    if (!have)
        canvas->text(canvas, 36, 27, "NO SAMPLE");
    zoom_text(canvas, 26, 6, out.ratio_q8);
    canvas->text(canvas, 52, 6, "P");
    number(canvas, 57, 6, (int)unit(f->word_values[FSMP_P_PITCH]) - 64);
    canvas->text(canvas, 5, 52, "STRT");
    number(canvas, 8, 46, (int)start);
    canvas->text(canvas, 30, 52, "REV");
    canvas->text(canvas, 31, 46, unit(f->word_values[FSMP_P_REV]) ? "ON" : "OFF");
    canvas->text(canvas, 55, 52, "GLID");
    number(canvas, 58, 46, (int)unit(f->word_values[FSMP_P_GLIDE]));
}

/* ZOOM: the turns of knob B on page 2 (the local control); the viewport keeps the steps. */
static void sample_event(void *arg, const dk_input_event *event, const dk_page_state *f)
{
    (void)arg;
    if (event->control != ZOOM_CONTROL || f->track >= 16)
        return;
    int32_t d = event->delta;
    if (d < -16)
        d = -16;
    if (d > 16)
        d = 16;
    dk_sample_viewport_zoom(&viewports[f->track], d);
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
static uint32_t click_track;

static const char *preset_name(int32_t i)
{
    return presets[i].name;
}

/* The ids of the four parameters, in the order of FSMP_P_*: a preset sets every control. */
static const char *const preset_ids[FSMP_P_COUNT] = {"pitch", "start", "reverse", "glide"};

static void preset_pick(int32_t index)
{
    for (uint32_t w = 0; w < FSMP_P_COUNT; w++) {
        dk_param_id p;
        if (dk_param_find("alexdorfler/freesample", preset_ids[w], &p) == DK_OK)
            dk_param_turn(p, click_track, (int32_t)presets[index].value[w] << 8);
    }
}

static dk_preset_list preset_list = DK_PRESET_LIST("FREESAMPLE PRESET", FSMP_PRESETS, preset_name, preset_pick);

static void pitch_click(void *arg, uint32_t track, int32_t value)
{
    (void)arg;
    (void)value;
    click_track = track;
    dk_preset_list_open(&preset_list);
}

static int32_t init(dk_module_ctx *ctx)
{
    /* the DSP reads the track's entry of the stock-slot table: the samples service fills it (no table of the module's own) */
    (void)dk_sample_stock_open(ctx);
    /* without core/ui a click on PTCH does nothing: the machine plays as before */
    dk_preset_list_init(ctx, &preset_list);
    return DK_OK;
}

static void fini(dk_module_ctx *ctx)
{
    (void)ctx;
    dk_preset_list_fini(&preset_list);
}

const dk_module_def dk_module = {.init = init, .fini = fini};

/* the places of the parameters in the table below, for the binds of the canvas page */
enum { AT_PITCH, AT_START, AT_REV, AT_GLIDE };

const dk_machine_def dk_module_machines[] = {
    {.size = sizeof(dk_machine_def),
     .id = "freesample",
     .label = "Freesample",
     .short_label = "FSMP"},
};
const uint32_t dk_module_machines_count = sizeof dk_module_machines / sizeof dk_module_machines[0];

/* DK_ROW_FADER: a fader is an LFO destination on the MOD page, the plain encoder is not (finding 196); REV is a switch.
   The words are in the order of FSMP_P_* (src/freesample.h); the stock TUNE (A) and the stock sample slot (D) stay. */
const dk_parameter_def dk_module_parameters[] = {
    {.size = sizeof(dk_parameter_def),
     .id = "pitch",
     .unit = "freesample",
     .label = "Pitch",
     .short_label = "PTCH",
     .min = 1 << 8,
     .max = 127 << 8,
     .def = FSMP_D_PITCH << 8,
     .feel = DK_ROW_FADER,
     .on_click = pitch_click}, /* a click lists the presets */
    {.size = sizeof(dk_parameter_def),
     .id = "start",
     .unit = "freesample",
     .label = "Start",
     .short_label = "STRT",
     .glyph = &dk_glyph_play_start_knob,
     .max = 127 << 8,
     .def = FSMP_D_START << 8,
     .feel = DK_ROW_FADER},
    {.size = sizeof(dk_parameter_def),
     .id = "reverse",
     .unit = "freesample",
     .label = "Reverse",
     .short_label = "REV",
     .max = 1 << 8,
     .def = FSMP_D_REV << 8,
     .feel = DK_ROW_ONOFF},
    {.size = sizeof(dk_parameter_def),
     .id = "glide",
     .unit = "freesample",
     .label = "Glide",
     .short_label = "GLID",
     .max = 127 << 8,
     .def = FSMP_D_GLIDE << 8,
     .feel = DK_ROW_FADER},
};
const uint32_t dk_module_parameters_count =
    sizeof dk_module_parameters / sizeof dk_module_parameters[0];

/* Page 2, after the knob page: ZOOM B, PITCH C, STRT E, REV F, GLID G; the slot is the stock knob D of page 1. */
const dk_page_def dk_module_pages[] = {
    {.size = sizeof(dk_page_def),
     .unit = "freesample",
     .label = "Freesample WAVE",
     .short_label = "FSMP",
     .draw = sample_draw,
     .input = sample_event,
     .binds = {[1] = {DK_BIND_LOCAL, ZOOM_CONTROL},
               [2] = {DK_BIND_PARAM, AT_PITCH},
               [4] = {DK_BIND_PARAM, AT_START},
               [5] = {DK_BIND_PARAM, AT_REV},
               [6] = {DK_BIND_PARAM, AT_GLIDE}}},
};
const uint32_t dk_module_pages_count = sizeof dk_module_pages / sizeof dk_module_pages[0];