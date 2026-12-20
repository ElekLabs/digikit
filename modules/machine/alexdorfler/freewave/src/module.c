/* The machine of alexdorfler/freewave, declared by builder calls in init: one machine `freewave` with six parameters on its knob page, in the
   order of FW_P_* (src/freewave.h): TABL, POS, WARP, MODE, OSCB, N/S on knobs B C E F G H; knob A stays TUNE. A second page (a canvas page)
   has the same controls with their names and a picture of oscillator A's wave. The track's own FLTR, AMP and LFO pages shape the voice after
   the oscillators, as on a sample. The DSP is src/dsp/freewave.s. */
#include <dk/core/module.h>
#include <dk/gen/page_consts.h>
#include <dk/gen/machine.h>
#include <dk/platform/param.h>
#include <dk/platform/ui.h>
#include <dk/page/preset_list.h>
#include <dk/page/page.h>
#include <dk_glyphs.h>
#include "freewave.h"
#include "shapes.h"
#include "module_ids.h"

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

static void preset_pick(int32_t index)
{
    for (uint32_t w = 0; w < FW_P_COUNT; w++)
        dk_machine_param_set(click_track, w, (int32_t)presets[index].value[w] << 8);
}

static dk_preset_list preset_list =
    DK_PRESET_LIST("FREEWAVE PRESET", FW_PRESETS, preset_name, preset_pick);

static void table_click(void *arg, uint32_t track)
{
    (void)arg;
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

static void number(const dk_page_canvas_v1 *c, int x, int y, unsigned v)
{
    char text[4];
    unsigned at = 0;
    if (v >= 100)
        text[at++] = (char)('0' + v / 100);
    if (v >= 10)
        text[at++] = (char)('0' + v / 10 % 10);
    text[at++] = (char)('0' + v % 10);
    text[at] = 0;
    c->text(x, y, text);
}

/* One period of oscillator A at POS (before the warp) in 64 columns, as connected vertical lines around the row y. */
static void wave_draw(const dk_page_canvas_v1 *c, int x, int y, unsigned table, unsigned pos)
{
    unsigned place = pos * (FW_FRAMES - 1), frame = at_most(place / 127, FW_FRAMES - 2);
    int part = (int)(place - frame * 127), last = 0;
    const int8_t *a = shapes[table * FW_FRAMES + frame], *b = shapes[table * FW_FRAMES + frame + 1];
    for (int n = 0; n < 64; n++) {
        int i = n / 2 % 32, k = (n / 2 + 1) % 32;
        int va = (n & 1) ? a[i] + a[k] : 2 * a[i], vb = (n & 1) ? b[i] + b[k] : 2 * b[i];
        int v = y - (va * (127 - part) + vb * part) / 254;
        int lo = n && last < v ? last : v, hi = n && last > v ? last : v;
        c->fill_rect(x + n, lo, x + n, hi, 1);
        last = v;
    }
}

static void page_draw(void *arg, const dk_page_frame *f)
{
    const dk_page_canvas_v1 *c = &f->canvas;
    (void)arg;
    if (f->version != 1 || f->size < sizeof(*f) || f->word_count < FW_P_COUNT)
        return;
    unsigned table = at_most(unit(f->word_values[FW_P_TABLE]), FW_TABLES * FW_TABLES - 1);
    unsigned pos = unit(f->word_values[FW_P_POS]),
             mode = at_most(unit(f->word_values[FW_P_MODE]), FW_MODES - 1);
    unsigned b = unit(f->word_values[FW_P_OSCB]), mix = unit(f->word_values[FW_P_MIX]);
    c->text(2, 6, "A");
    c->text(10, 6, table_names[table / FW_TABLES]);
    c->text(44, 6, "B");
    c->text(52, 6, b ? table_names[table % FW_TABLES] : "OFF");
    number(c, 84, 6, pos);
    wave_draw(c, 1, 20, table / FW_TABLES, pos);
    c->text(70, 17, warp_names[(mode & 7) | (mode >> 4) << 3]);
    if (mode & 8)
        c->text(70, 27, "UNI 3");
    c->text(4, 52, "WARP");
    number(c, 7, 45, unit(f->word_values[FW_P_WARP]));
    c->text(29, 52, "MODE");
    number(c, 33, 45, mode);
    c->text(54, 52, "OSCB");
    if (b >= 64)
        c->text(57, 45, intervals[(b - 64) / 8]);
    else
        number(c, 59, 45, b);
    c->text(79, 52, mix < 64 ? "NOIS" : mix > 64 ? "SUB" : "N/S");
    number(c, 82, 45, mix < 64 ? 64 - mix : mix - 64);
}

static void no_event(void *arg, const dk_page_event *event)
{
    (void)arg;
    (void)event;
}

static int32_t init(dk_module_ctx *ctx)
{
    dk_machine *m = dk_machine_add(ctx, DK_MACHINE_ID_FREEWAVE, "Freewave", "FWAV");
    dk_page *p = dk_machine_add_page(m, "Freewave", "FWAV");
    /* DK_ROW_FADER: a fader is an LFO destination on the MOD page, the plain encoder is not (finding 196) */
    dk_param *table = dk_machine_page_add_param(p, "Tables", "TABL", FW_D_TABLE);
    dk_machine_param_set_row(table, DK_ROW_FADER);
    dk_machine_param_set_range(table, 0, FW_TABLES * FW_TABLES - 1);
    dk_machine_param_set_glyph(table,
                               &dk_glyph_osc_table_name); /* the names in place of the knob */
    dk_machine_param_on_click(table, table_click, 0);     /* a click lists the presets */
    dk_param *pos = dk_machine_page_add_param(p, "Position", "POS", FW_D_POS);
    dk_machine_param_set_row(pos, DK_ROW_FADER);
    dk_param *warp = dk_machine_page_add_param(p, "Warp", "WARP", FW_D_WARP);
    dk_machine_param_set_row(warp, DK_ROW_FADER);
    dk_param *mode = dk_machine_page_add_param(p, "Warp Mode", "MODE", FW_D_MODE);
    dk_machine_param_set_row(mode, DK_ROW_FADER);
    dk_machine_param_set_range(mode, 0, FW_MODES - 1);
    dk_machine_param_set_glyph(mode, &dk_glyph_osc_warp_name);
    dk_param *oscb = dk_machine_page_add_param(p, "Osc B", "OSCB", FW_D_OSCB);
    dk_machine_param_set_row(oscb, DK_ROW_FADER);
    dk_param *mix = dk_machine_page_add_param(p, "Noise/Sub", "N/S", FW_D_MIX);
    dk_machine_param_set_row(mix, DK_ROW_FADER);

    /* Page 2, after the knob page: the same words on the same knobs as page 1. */
    dk_page *view = dk_machine_add_page(m, "Freewave WAVE", "FWAV");
    dk_machine_page_set_canvas(view, 0, page_draw, no_event, 0);
    dk_machine_page_bind(view, table, 1);
    dk_machine_page_bind(view, pos, 2);
    dk_machine_page_bind(view, warp, 4);
    dk_machine_page_bind(view, mode, 5);
    dk_machine_page_bind(view, oscb, 6);
    dk_machine_page_bind(view, mix, 7);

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
