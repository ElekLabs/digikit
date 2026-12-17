/* The machine of alexdorfler/freesynth, declared by builder calls in init: one machine `freesynth` with six parameters on its knob page,
   in the order of FS_P_* (src/freesynth.h): TYPE, WAVE, EDIT1, EDIT2, GLIDE, LEVEL on knobs B C E F G H; knob A stays TUNE.
   A second page follows it (a canvas page): the names of the type and its wave, or the sample of a type that plays one.
   The track's own FLTR, AMP and LFO pages shape the voice after the oscillator, as on a sample. The DSP is src/dsp/freesynth.s.
   PCM+COMB and PCM+WS play an entry of the module's sample pool (16 entries, <dk/sample/pool.h>): WAVE 0 .. 15 picks it. A click on WAVE
   (either page) opens the pool list, as the sample slot does: YES on an entry opens the file browser, YES on a file loads it, sets WAVE to
   the entry and returns to the page. */
#include <dk/core/module.h>
#include <dk/gen/page_consts.h>
#include <dk/gen/machine.h>
#include <dk/platform/param.h>
#include <dk/platform/ui.h>
#include <dk/sample/pool.h>
#include <dk/sample/picker.h>
#include <dk/page/page.h>
#include <dk/page/widgets.h>
#include <dk/sample/view.h>
#include <dk_glyphs.h>
#include "freesynth.h"
#include "module_ids.h"

static dk_sample_pool *g_pool;
static dk_sample_peak peaks[DK_SAMPLE_PEAK_BINS]; /* the overview of the shown entry (page 2) */
static int32_t peak_count;
static uint32_t peak_slot = DK_SAMPLE_POOL_ENTRIES, peak_token, peak_failed[DK_SAMPLE_POOL_ENTRIES];

/* the names page 2 shows, in the order of the table in src/freesynth.h (the DSP's own order and limits) */
static const char *const type_names[FS_TYPES] = {"WAVE FORM", "DUAL",      "CHORD",    "UNISON",
                                                 "RING MOD",  "OSC SYNC",  "VPM",      "WAVESHAPER",
                                                 "CROSS MOD", "ADDITIVE",  "FORMANT",  "COMB",
                                                 "NOISE",     "PCM+COMB",  "AUDIO IN", "PCM+WS"};
static const char *const wave_names[] = {"SAW", "SQUARE", "TRI", "SIN", "NOISE"};
static const char *const pulse_names[] = {"SAW", "PULSE", "TRI", "SIN"}; /* types whose square has a width */
static const char *const shaper_names[] = {"TYPE 1", "TYPE 2"};
static const char *const no_waves[] = {"-"};
static const char *const no_input[] = {"NO SOUND"}; /* a machine has no audio input */
static const char *const voice_names[] = {"X3", "X4", "X4", "X4"};

/* The WAVE list of each type: `count` names, or with `seconds` a list of pairs (WAVE is `seconds` x first + second). The pool types draw their sample. */
typedef struct wave_list {
    const char *const *names;
    const char *const *second;
    uint8_t count, seconds;
} wave_list;
static const wave_list wave_lists[FS_TYPES] = {
    {pulse_names, 0, 4, 0},            /* WAVE FORM */
    {wave_names, wave_names, 4, 5},    /* DUAL */
    {wave_names, 0, 4, 0},             /* CHORD */
    {wave_names, voice_names, 4, 4},   /* UNISON */
    {wave_names, wave_names, 4, 5},    /* RING MOD */
    {pulse_names, 0, 4, 0},            /* OSC SYNC */
    {wave_names, 0, 4, 0},             /* VPM */
    {shaper_names, 0, 2, 0},           /* WS */
    {wave_names, wave_names, 4, 5},    /* CROSS MOD */
    {wave_names, 0, 4, 0},             /* ADDITIVE */
    {no_waves, 0, 1, 0},               /* FORMANT */
    {wave_names, 0, 5, 0},             /* COMB */
    {no_waves, 0, 1, 0},               /* NOISE */
    {no_waves, 0, 1, 0},               /* PCM+COMB */
    {no_input, 0, 1, 0},               /* AUDIO IN */
    {no_waves, 0, 1, 0}};              /* PCM+WS */
static const char *const chord_names[] = {"MAJOR", "6TH",  "7TH",  "MAJ7",   "M7(B5) A", "MINOR",
                                          "MIN6",  "MIN7", "MMAJ7", "DIM",   "DIM7",     "M7(B5)",
                                          "AUG",   "AUG7", "SUS4",  "SUS7"};

static unsigned unit(int32_t raw)
{
    unsigned v = raw <= 0 ? 0 : (unsigned)raw >> 8;
    return v > 127 ? 127 : v;
}

static int is_pcm(const dk_page_frame *f)
{
    unsigned type = unit(f->word_values[FS_P_TYPE]);
    return type == 13 || type == 15;
}

/* The pool entry WAVE selects: the DSP clamps a WAVE above the pool to its last entry. */
static unsigned wave_slot(const dk_page_frame *f)
{
    unsigned v = unit(f->word_values[FS_P_WAVE]);
    return v > DK_SAMPLE_POOL_ENTRIES - 1 ? DK_SAMPLE_POOL_ENTRIES - 1 : v;
}

static unsigned sample_state(unsigned slot, dk_sample_info *info)
{
    int status;
    if (g_pool && dk_sample_pool_info(g_pool, slot, info) == 0)
        return DK_WIDGET_SAMPLE_READY;
    status = g_pool ? dk_sample_pool_status(g_pool, slot) : DK_SAMPLE_UNUSED;
    return status == DK_SAMPLE_UNUSED ? DK_WIDGET_SAMPLE_EMPTY
           : status < 0               ? DK_WIDGET_SAMPLE_MISSING
                                      : DK_WIDGET_SAMPLE_LOADING;
}

static int frame_ok(const dk_page_frame *f)
{
    return f->version == 1 && f->size >= sizeof(*f) && f->track < 16 && f->word_count >= FS_P_LEVEL + 1;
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

static unsigned at_most(unsigned v, unsigned last)
{
    return v > last ? last : v;
}

/* The wave WAVE picks for a type without a sample; a WAVE above the type's list is its last, as in the DSP. */
static void wave_draw(const dk_page_canvas_v1 *c, int x, int y, unsigned type, unsigned wave)
{
    const wave_list *l = &wave_lists[type];
    if (!l->second) {
        c->text(x, y, l->names[at_most(wave, l->count - 1u)]);
        return;
    }
    wave = at_most(wave, (unsigned)l->count * l->seconds - 1u);
    c->text(x, y, l->names[wave / l->seconds]);
    c->text(x + 36, y, l->second[wave % l->seconds]);
}

/* Page 2 of PCM+COMB and PCM+WS: the pool entry WAVE picks (dotted: empty) and the whole sample, which loops from start to end. */
static void sample_draw(const dk_page_canvas_v1 *c, const dk_page_frame *f)
{
    dk_sample_info info;
    dk_sample_view_rect plot = {0, 22, 98, 40};
    uint32_t frames = 127;
    unsigned bins = 0;
    unsigned slot = wave_slot(f);
    unsigned state = sample_state(slot, &info);
    if (state == DK_WIDGET_SAMPLE_READY) {
        frames = info.frames ? info.frames : 1;
        if (slot != peak_slot || info.token != peak_token) {
            peak_slot = slot;
            peak_token = info.token;
            peak_count = 0;
        }
        if (peak_count <= 0 && peak_failed[slot] != info.token) {
            peak_count = dk_sample_pool_peaks(g_pool, slot, info.token, peaks, sizeof(peaks));
            if (peak_count <= 0)
                peak_failed[slot] = info.token;
        }
        if (peak_count > 0)
            bins = (unsigned)peak_count;
    } else {
        peak_slot = DK_SAMPLE_POOL_ENTRIES;
    }
    dk_page_sample(c, 70, 0, slot, state);
    dk_sample_view_draw(c, plot, frames, 0, frames, bins ? peaks : 0, bins, 0, 0, 0, frames);
}

/* Page 2: the names of TYPE (B) and WAVE (C), of the chord (EDIT1) for CHORD, the sample for a type that plays one; then EDIT1 at E,
   EDIT2 at F, GLIDE at G, LEVEL at H. */
static void page_draw(void *arg, const dk_page_frame *f)
{
    const dk_page_canvas_v1 *c = &f->canvas;
    (void)arg;
    if (!frame_ok(f))
        return;
    unsigned type = at_most(unit(f->word_values[FS_P_TYPE]), FS_TYPES - 1);
    number(c, 2, 6, type);
    c->text(16, 6, type_names[type]);
    if (is_pcm(f)) {
        sample_draw(c, f);
    } else {
        c->text(2, 20, "WAVE");
        wave_draw(c, 30, 20, type, unit(f->word_values[FS_P_WAVE]));
        if (type == 2) {
            c->text(2, 32, "CHORD");
            c->text(30, 32, chord_names[unit(f->word_values[FS_P_EDIT1]) / 8]);
        }
    }
    c->text(5, 52, "ED1");
    number(c, 7, 46, unit(f->word_values[FS_P_EDIT1]));
    c->text(30, 52, "ED2");
    number(c, 32, 46, unit(f->word_values[FS_P_EDIT2]));
    c->text(55, 52, "GLID");
    number(c, 58, 46, unit(f->word_values[FS_P_GLIDE]));
    c->text(81, 52, "LEV");
    number(c, 83, 46, unit(f->word_values[FS_P_LEVEL]));
}

static void no_event(void *arg, const dk_page_event *event)
{
    (void)arg;
    (void)event;
}

static dk_ui *g_ui;
static uint32_t click_track; /* the track of the page the WAVE click came from: where the pick sets WAVE */

static void wave_pick(void *arg, int32_t index)
{
    int32_t rc;
    (void)arg;
    rc = dk_machine_param_set(click_track, FS_P_WAVE, index << 8);
    if (rc == DK_PARAM_E_HELD)
        dk_ui_toast(g_ui, "RELEASE TRIG TO SET WAVE");
    else if (rc < 0)
        dk_ui_toast(g_ui, "WAVE NOT SET");
}

/* The presets: a click on TYPE lists them, YES sets the six controls (units, in the order of FS_P_*). None uses a sample type: they sound
   without a loaded wave. The track's FLTR, AMP and LFO pages stay as they are. */
typedef struct preset {
    const char *name;
    uint8_t value[6];
} preset;
static const preset presets[] = {
    {"FAT SAW", {3, 1, 40, 64, 0, 100}},
    {"FIFTH LEAD", {0, 1, 50, 91, 20, 75}},
    {"OCTAVE BASS", {1, 1, 64, 17, 0, 100}},
    {"MINOR CHORD", {2, 0, 40, 64, 0, 90}},
    {"MAJ7 PAD", {2, 2, 24, 80, 0, 100}},
    {"RING BELL", {4, 18, 100, 83, 0, 100}},
    {"SYNC SCREAM", {5, 0, 30, 70, 0, 100}},
    {"VPM KEYS", {6, 3, 40, 54, 0, 100}},
    {"GROWL", {7, 0, 80, 64, 0, 100}},
    {"CROSS METAL", {8, 3, 70, 90, 0, 100}},
    {"ADD ORGAN", {9, 3, 54, 73, 0, 100}},
    {"FORMANT VOX", {10, 0, 60, 70, 0, 80}},
    {"COMB STRING", {11, 0, 110, 0, 0, 100}},
    {"WIND", {12, 0, 10, 40, 0, 100}},
    {"SUB GLIDE", {0, 3, 0, 64, 60, 100}},
    {"DETUNE DUAL", {1, 0, 64, 65, 0, 100}},
    {"ACID SAW", {0, 0, 20, 64, 30, 100}},
    {"THIN PULSE", {0, 1, 90, 64, 0, 90}},
    {"HOOVER", {3, 1, 90, 64, 40, 100}},
    {"SINE UNISON", {3, 13, 30, 64, 0, 100}},
    {"SEVENTH CHORD", {2, 0, 16, 64, 0, 90}},
    {"SUS CHORD", {2, 1, 112, 90, 0, 85}},
    {"DIM STAB", {2, 0, 72, 40, 0, 90}},
    {"RING LOW", {4, 3, 70, 40, 0, 100}},
    {"SYNC SWEEP", {5, 1, 60, 40, 0, 80}},
    {"VPM BASS", {6, 0, 45, 54, 0, 100}},
    {"SOFT FOLD", {7, 1, 40, 64, 0, 100}},
    {"CROSS BELL", {8, 18, 90, 100, 0, 100}},
    {"ADD BRIGHT", {9, 0, 54, 65, 0, 100}},
    {"ADD BELL", {9, 3, 63, 80, 0, 100}},
    {"COMB BELL", {11, 1, 100, 31, 0, 127}},
    {"NOISE SNARE", {12, 0, 0, 90, 0, 100}},
    {"SQUARE BASS", {0, 1, 0, 64, 0, 100}},
    {"TRI LEAD", {0, 2, 30, 111, 15, 90}},
    {"BREATHY SAW", {1, 4, 40, 64, 0, 100}},
    {"SQUARE OCTAVES", {1, 6, 64, 17, 0, 100}},
    {"MAJOR STAB", {2, 1, 0, 64, 0, 90}},
    {"MIN7 PAD", {2, 2, 60, 80, 0, 100}},
    {"AUG RISE", {2, 0, 100, 64, 0, 90}},
    {"UNI SQUARE", {3, 5, 40, 64, 0, 100}},
    {"UNI TRI PAD", {3, 9, 30, 64, 0, 100}},
    {"RING TRI", {4, 12, 90, 91, 0, 100}},
    {"SYNC PULSE", {5, 1, 30, 100, 0, 90}},
    {"VPM BELL", {6, 3, 60, 100, 0, 100}},
    {"HARD FOLD", {7, 1, 90, 64, 0, 90}},
    {"CROSS BASS", {8, 13, 40, 17, 0, 100}},
    {"COMB PLUCK", {11, 4, 100, 40, 0, 100}},
    {"NOISE HAT", {12, 0, 0, 120, 0, 90}}};
#define FS_PRESETS (int32_t)(sizeof presets / sizeof presets[0])
/* The firmware's choice window takes at most 32 rows (MAX_CHOICE of runtime/platform/ui), so the presets come in pages of FS_PAGE with one more
   row that turns to the other page. */
#define FS_PAGE 31
#define FS_PAGES ((FS_PRESETS + FS_PAGE - 1) / FS_PAGE)
static const char *page_names[FS_PAGES][FS_PAGE + 1];
static int32_t page_count[FS_PAGES];
static int32_t last_preset;
static void open_page(int32_t page, int32_t start);

static void preset_pick(void *arg, int32_t index)
{
    int32_t page = (int32_t)(uintptr_t)arg, preset;
    if (index < 0 || index >= page_count[page])
        return;
    if (index == page_count[page] - 1 && FS_PAGES > 1) {
        /* the last row turns the page; the window has closed itself before this call, so the next one may open */
        int32_t next = (page + 1) % FS_PAGES;
        open_page(next, 0);
        return;
    }
    preset = page * FS_PAGE + index;
    last_preset = preset;
    for (uint32_t w = 0; w < 6; w++)
        dk_machine_param_set(click_track, w, (int32_t)presets[preset].value[w] << 8);
    dk_ui_toast(g_ui, presets[preset].name);
}

static void open_page(int32_t page, int32_t start)
{
    dk_ui_choice_at(g_ui, FS_PAGES > 1 && page > 0 ? "FREESYNTH PRESET 2" : "FREESYNTH PRESET", page_names[page], page_count[page], start,
                    preset_pick, (void *)(uintptr_t)page);
}

static void type_click(void *arg, uint32_t track)
{
    (void)arg;
    click_track = track;
    open_page(last_preset / FS_PAGE, last_preset % FS_PAGE);
}

static void wave_click(void *arg, uint32_t track)
{
    int32_t raw;
    (void)arg;
    click_track = track;
    raw = dk_machine_param_get(track, FS_P_WAVE);
    raw = DK_PARAM_IS_ERROR(raw) || raw < 0 ? -1 : (int32_t)(raw >> 8);
    if (raw > (int32_t)DK_SAMPLE_POOL_ENTRIES - 1)
        raw = (int32_t)DK_SAMPLE_POOL_ENTRIES - 1; /* a WAVE above the pool picks its last entry, as the DSP does */
    dk_sample_picker_open_pool(raw, wave_pick, 0);
}

static int32_t init(dk_module_ctx *ctx)
{
    dk_sample_pool *pool;
    dk_files *files;
    dk_settings *settings;
    int32_t r;

    dk_machine *m = dk_machine_add(ctx, DK_MACHINE_ID_FREESYNTH, "Freesynth", "FSYN");
    dk_page *p = dk_machine_add_page(m, "Freesynth", "FSYN");

    /* DK_ROW_FADER: a fader is an LFO destination on the MOD page, the plain encoder is not (finding 196) */
    dk_param *type = dk_machine_page_add_param(p, "Type", "TYPE", FS_D_TYPE);
    dk_machine_param_set_row(type, DK_ROW_FADER);
    dk_machine_param_set_range(type, 0, FS_TYPES - 1);
    dk_machine_param_set_glyph(type, &dk_glyph_osc_type_name); /* the type's name in place of the knob */
    dk_machine_param_on_click(type, type_click, 0);             /* a click lists the presets */
    dk_param *wave = dk_machine_page_add_param(p, "Wave", "WAVE", FS_D_WAVE);
    dk_machine_param_set_row(wave, DK_ROW_FADER);
    dk_machine_param_set_range(wave, 0, FS_WAVES - 1);
    dk_machine_param_on_click(wave, wave_click, 0);
    dk_param *edit1 = dk_machine_page_add_param(p, "Edit 1", "ED1", FS_D_EDIT1);
    dk_machine_param_set_row(edit1, DK_ROW_FADER);
    dk_param *edit2 = dk_machine_page_add_param(p, "Edit 2", "ED2", FS_D_EDIT2);
    dk_machine_param_set_row(edit2, DK_ROW_FADER);
    dk_param *glide = dk_machine_page_add_param(p, "Glide", "GLID", FS_D_GLIDE);
    dk_machine_param_set_row(glide, DK_ROW_FADER);
    dk_param *level = dk_machine_page_add_param(p, "Level", "LEV", FS_D_LEVEL);
    dk_machine_param_set_row(level, DK_ROW_FADER);

    /* Page 2, after the knob page: TYPE B, WAVE C, EDIT1 E, EDIT2 F, GLIDE G, LEVEL H (the same words as page 1). */
    dk_page *view = dk_machine_add_page(m, "Freesynth WAVE", "FSYN");
    dk_machine_page_set_canvas(view, 0, page_draw, no_event, 0);
    dk_machine_page_bind(view, type, 1);
    dk_machine_page_bind(view, wave, 2);
    dk_machine_page_bind(view, edit1, 4);
    dk_machine_page_bind(view, edit2, 5);
    dk_machine_page_bind(view, glide, 6);
    dk_machine_page_bind(view, level, 7);

    for (int32_t page = 0; page < FS_PAGES; page++) {
        int32_t n = 0;
        for (int32_t i = page * FS_PAGE; i < FS_PRESETS && n < FS_PAGE; i++)
            page_names[page][n++] = presets[i].name;
        if (FS_PAGES > 1)
            page_names[page][n++] = page + 1 < FS_PAGES ? "MORE PRESETS" : "FIRST PRESETS";
        page_count[page] = n;
    }
    r = dk_sample_pool_open(ctx, &pool);
    if (r != DK_OK)
        return r;
    g_pool = pool;
    /* the picker is optional: when it cannot start, a click on WAVE does nothing. Without settings it does not keep the pool list. */
    if (dk_settings_open(ctx, &settings) != DK_OK)
        settings = 0;
    if (dk_files_open(ctx, &files) == DK_OK && dk_ui_open(ctx, &g_ui) == DK_OK)
        dk_sample_picker_init(pool, files, g_ui, settings);
    return DK_OK;
}

static void fini(dk_module_ctx *ctx)
{
    (void)ctx;
    dk_sample_picker_fini();
    g_ui = 0;
    g_pool = 0;
    peak_slot = DK_SAMPLE_POOL_ENTRIES;
}

const dk_module_def dk_module = {.init = init, .fini = fini};
