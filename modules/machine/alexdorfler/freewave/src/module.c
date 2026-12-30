/* The machine of alexdorfler/freewave, declared by tables: one machine `freewave` with six parameters on its knob page, in the
   order of FW_P_* (src/freewave.h): TABL, POS, WARP, MODE, OSCB, N/S on knobs B C E F G H; knob A stays TUNE. A second page (a canvas page)
   has the same controls with their names and a picture of oscillator A's wave. The track's own FLTR, AMP and LFO pages shape the voice after
   the oscillators, as on a sample. The DSP is src/dsp/freewave.s. */
#include <dk/core/module.h>
#include <dk/page/gen/page_consts.h>
#include <dk/page/page.h>
#include <dk/page/preset_list.h>
#include <dk/platform/declaration.h>
#include <dk/platform/parameters.h>
#include <dk_glyphs.h>
#include "freewave.h"
#include "shapes.h"

static const char *const table_names[FW_TABLES] = {"BASIC", "RESO",   "VOX",   "ORGAN",
                                                   "FM",    "HOLLOW", "METAL", "FOLD"};
static const char *const warp_names[FW_WARPS] = {
    "SYNC",  "BEND-", "BEND+", "PWM",  "ASYM-", "QUANT", "FM",    "RING",
    "ASYM+", "FLIP",  "MIRR",  "HARD", "SOFT",  "TUBE",  "RECT",  "SELF",
    "LPF",   "HPF",   "STOMP", "TAPE", "ZSQR",  "DIODE", "LFOLD", "SFOLD"};
/* OSCB 64 .. 127 in eights: the intervals of _fw_intervals in the DSP, in semitones */
static const char *const intervals[8] = {"-24", "-12", "+5", "+7", "+12", "+19", "+24", "+36"};

/* The presets: a click on TABL lists them, YES sets the six controls (units, in the order of FW_P_*). The track's FLTR, AMP and LFO pages stay
   as they are. */
typedef struct preset {
    char name
        [13]; /* in place: a pointer and its relocation cost more, and the file is close to the 128 KiB a module may have */
    uint8_t value[FW_P_COUNT];
} preset;
static const preset presets[] = {
    {"SUPERSAW", {0, 51, 0, 8, 12, 64}},      {"SYNC LEAD", {0, 51, 77, 0, 0, 64}},
    {"VOX PAD", {18, 40, 0, 8, 20, 64}},      {"TALK BASS", {18, 0, 0, 0, 72, 110}},
    {"ORGAN", {27, 80, 0, 0, 96, 64}},        {"FM BELL", {36, 70, 40, 6, 112, 64}},
    {"FM BASS", {32, 30, 30, 6, 72, 100}},    {"RESO SWEEP", {9, 64, 53, 0, 8, 64}},
    {"HOLLOW PWM", {45, 50, 93, 3, 0, 90}},   {"METAL RING", {54, 60, 80, 7, 88, 64}},
    {"FOLD GROWL", {56, 90, 70, 1, 72, 64}},  {"BIT SQUARE", {4, 76, 100, 5, 0, 64}},
    {"ASYM PLUCK", {1, 51, 90, 4, 1, 64}},    {"NOISE HIT", {62, 100, 60, 7, 120, 20}},
    {"SUB BASS", {0, 0, 0, 0, 0, 127}},       {"WIDE FOLD", {63, 60, 30, 9, 104, 64}},
    {"UNI SQUARE", {0, 76, 0, 8, 96, 64}},    {"FIFTH LEAD", {0, 51, 61, 0, 88, 64}},
    {"RESO ACID", {9, 90, 0, 0, 0, 100}},     {"VOWEL MORPH", {18, 64, 40, 1, 4, 64}},
    {"CHOIR", {19, 30, 0, 8, 96, 64}},        {"DRAWBAR BASS", {27, 20, 0, 0, 72, 100}},
    {"E-PIANO", {32, 20, 25, 6, 96, 64}},     {"GLASS KEYS", {36, 40, 20, 6, 120, 64}},
    {"BREATH FLUTE", {45, 20, 0, 0, 0, 50}},  {"PWM STRINGS", {0, 76, 97, 11, 6, 64}},
    {"METAL BELL", {54, 30, 0, 0, 104, 64}},  {"RING BELL", {0, 0, 100, 7, 104, 64}},
    {"FOLD BASS", {56, 40, 61, 0, 72, 110}},  {"LOFI STEPS", {4, 51, 110, 5, 0, 64}},
    {"BENT SAW", {0, 51, 120, 2, 0, 64}},     {"WIND NOISE", {0, 0, 0, 0, 0, 0}},
    {"MIRROR LEAD", {0, 51, 90, 18, 6, 64}},  {"FLIP ORGAN", {27, 60, 40, 17, 96, 64}},
    {"CLIP BASS", {0, 30, 110, 19, 72, 100}}, {"WARM SAW", {0, 51, 40, 28, 8, 64}},
    {"TUBE VOX", {18, 50, 100, 21, 0, 80}},   {"RECT GROWL", {56, 60, 50, 22, 72, 100}},
    {"SELF ACID", {0, 51, 60, 23, 0, 90}},    {"THIN REED", {1, 51, 90, 24, 8, 64}},
    {"STOMP LEAD", {0, 51, 70, 34, 6, 64}},   {"TAPE BASS", {0, 20, 90, 35, 72, 110}},
    {"FOLD BELL", {0, 0, 40, 38, 104, 64}},   {"DARK FOLD", {0, 25, 30, 47, 8, 90}}};
#define FW_PRESETS (int32_t)(sizeof presets / sizeof presets[0])
static uint32_t click_track;

static const char *preset_name(int32_t i)
{
    return presets[i].name;
}

/* The ids of the six parameters, in the order of FW_P_*: a preset sets every control. */
static const char *const preset_ids[FW_P_COUNT] = {"tables", "position", "warp", "warp-mode",
                                                   "osc-b",  "noise-sub"};

static void preset_pick(int32_t index)
{
    for (uint32_t w = 0; w < FW_P_COUNT; w++) {
        dk_param_id p;
        if (dk_param_find("alexdorfler/freewave", preset_ids[w], &p) == DK_OK)
            dk_param_turn(p, click_track, (int32_t)presets[index].value[w] << 8);
    }
}

static dk_preset_list preset_list =
    DK_PRESET_LIST("FREEWAVE PRESET", FW_PRESETS, preset_name, preset_pick);

static void table_click(void *arg, uint32_t track, int32_t value)
{
    (void)arg;
    (void)value;
    click_track = track;
    dk_preset_list_open(&preset_list);
}

static unsigned at_most(unsigned v, unsigned last)
{
    return v > last ? last : v;
}

static unsigned unit(int32_t raw)
{
    return raw <= 0 ? 0 : at_most((unsigned)raw >> 8, 127);
}

static void number(const dk_canvas *c, int x, int y, unsigned v)
{
    char text[4];
    unsigned at = 0;
    if (v >= 100)
        text[at++] = (char)('0' + v / 100);
    if (v >= 10)
        text[at++] = (char)('0' + v / 10 % 10);
    text[at++] = (char)('0' + v % 10);
    text[at] = 0;
    c->text(c, x, y, text);
}

/* One period of oscillator A at POS (before the warp) in 64 columns, as connected vertical lines around the row y. */
static void wave_draw(const dk_canvas *c, int x, int y, unsigned table, unsigned pos)
{
    unsigned place = pos * (FW_FRAMES - 1), frame = at_most(place / 127, FW_FRAMES - 2);
    int part = (int)(place - frame * 127), last = 0;
    const int8_t *a = shapes[table * FW_FRAMES + frame], *b = shapes[table * FW_FRAMES + frame + 1];
    for (int n = 0; n < 64; n++) {
        int i = n / 2 % 32, k = (n / 2 + 1) % 32;
        int va = (n & 1) ? a[i] + a[k] : 2 * a[i], vb = (n & 1) ? b[i] + b[k] : 2 * b[i];
        int v = y - (va * (127 - part) + vb * part) / 254;
        int lo = n && last < v ? last : v, hi = n && last > v ? last : v;
        c->fill_rect(c, x + n, lo, x + n, hi, 1);
        last = v;
    }
}

static void page_draw(void *arg, const dk_canvas *canvas, const dk_page_state *f)
{
    (void)arg;
    if (f->version != 1 || f->size < sizeof(*f) || f->word_count < FW_P_COUNT)
        return;
    unsigned table = at_most(unit(f->word_values[FW_P_TABLE]), FW_TABLES * FW_TABLES - 1);
    unsigned pos = unit(f->word_values[FW_P_POS]),
             mode = at_most(unit(f->word_values[FW_P_MODE]), FW_MODES - 1);
    unsigned b = unit(f->word_values[FW_P_OSCB]), mix = unit(f->word_values[FW_P_MIX]);
    canvas->text(canvas, 2, 6, "A");
    canvas->text(canvas, 10, 6, table_names[table / FW_TABLES]);
    canvas->text(canvas, 44, 6, "B");
    canvas->text(canvas, 52, 6, b ? table_names[table % FW_TABLES] : "OFF");
    number(canvas, 84, 6, pos);
    wave_draw(canvas, 1, 20, table / FW_TABLES, pos);
    canvas->text(canvas, 70, 17, warp_names[(mode & 7) | (mode >> 4) << 3]);
    if (mode & 8)
        canvas->text(canvas, 70, 27, "UNI 3");
    canvas->text(canvas, 4, 52, "WARP");
    number(canvas, 7, 45, unit(f->word_values[FW_P_WARP]));
    canvas->text(canvas, 29, 52, "MODE");
    number(canvas, 33, 45, mode);
    canvas->text(canvas, 54, 52, "OSCB");
    if (b >= 64)
        canvas->text(canvas, 57, 45, intervals[(b - 64) / 8]);
    else
        number(canvas, 59, 45, b);
    canvas->text(canvas, 79, 52, mix < 64 ? "NOIS" : mix > 64 ? "SUB" : "N/S");
    number(canvas, 82, 45, mix < 64 ? 64 - mix : mix - 64);
}

/* The canvas page has no local controls of its own: every turn is a bound parameter. */
static void no_event(void *arg, const dk_input_event *event, const dk_page_state *f)
{
    (void)arg;
    (void)event;
    (void)f;
}

static int32_t init(dk_module_ctx *ctx)
{
    /* without core/ui a click on TABL does nothing: the machine plays as before */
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
enum { AT_TABLES, AT_POSITION, AT_WARP, AT_WARP_MODE, AT_OSC_B, AT_NOISE_SUB };

const dk_machine_def dk_module_machines[] = {
    {.size = sizeof(dk_machine_def),
     .id = "freewave",
     .label = "Freewave",
     .short_label = "FWAV"},
};
const uint32_t dk_module_machines_count = sizeof dk_module_machines / sizeof dk_module_machines[0];

/* DK_ROW_FADER: a fader is an LFO destination on the MOD page, the plain encoder is not (finding 196).
   The words are in the order of FW_P_* (src/freewave.h); knob A stays the stock TUNE. */
const dk_parameter_def dk_module_parameters[] = {
    {.size = sizeof(dk_parameter_def),
     .id = "tables",
     .unit = "freewave",
     .label = "Tables",
     .short_label = "TABL",
     .glyph = &dk_glyph_osc_table_name, /* the names in place of the knob */
     .max = (FW_TABLES * FW_TABLES - 1) << 8,
     .def = FW_D_TABLE << 8,
     .feel = DK_ROW_FADER,
     .on_click = table_click}, /* a click lists the presets */
    {.size = sizeof(dk_parameter_def),
     .id = "position",
     .unit = "freewave",
     .label = "Position",
     .short_label = "POS",
     .max = 127 << 8,
     .def = FW_D_POS << 8,
     .feel = DK_ROW_FADER},
    {.size = sizeof(dk_parameter_def),
     .id = "warp",
     .unit = "freewave",
     .label = "Warp",
     .short_label = "WARP",
     .max = 127 << 8,
     .def = FW_D_WARP << 8,
     .feel = DK_ROW_FADER},
    {.size = sizeof(dk_parameter_def),
     .id = "warp-mode",
     .unit = "freewave",
     .label = "Warp Mode",
     .short_label = "MODE",
     .glyph = &dk_glyph_osc_warp_name,
     .max = (FW_MODES - 1) << 8,
     .def = FW_D_MODE << 8,
     .feel = DK_ROW_FADER},
    {.size = sizeof(dk_parameter_def),
     .id = "osc-b",
     .unit = "freewave",
     .label = "Osc B",
     .short_label = "OSCB",
     .max = 127 << 8,
     .def = FW_D_OSCB << 8,
     .feel = DK_ROW_FADER},
    {.size = sizeof(dk_parameter_def),
     .id = "noise-sub",
     .unit = "freewave",
     .label = "Noise/Sub",
     .short_label = "N/S",
     .max = 127 << 8,
     .def = FW_D_MIX << 8,
     .feel = DK_ROW_FADER},
};
const uint32_t dk_module_parameters_count =
    sizeof dk_module_parameters / sizeof dk_module_parameters[0];

/* Page 2, after the knob page: the same words on the same knobs as page 1. */
const dk_page_def dk_module_pages[] = {
    {.size = sizeof(dk_page_def),
     .unit = "freewave",
     .label = "Freewave WAVE",
     .short_label = "FWAV",
     .draw = page_draw,
     .input = no_event,
     .binds = {[1] = {DK_BIND_PARAM, AT_TABLES},
               [2] = {DK_BIND_PARAM, AT_POSITION},
               [4] = {DK_BIND_PARAM, AT_WARP},
               [5] = {DK_BIND_PARAM, AT_WARP_MODE},
               [6] = {DK_BIND_PARAM, AT_OSC_B},
               [7] = {DK_BIND_PARAM, AT_NOISE_SUB}}},
};
const uint32_t dk_module_pages_count = sizeof dk_module_pages / sizeof dk_module_pages[0];