/* The machine of alexdorfler/freesynth, declared by tables: one machine `freesynth` with six parameters on its knob page,
   in the order of FS_P_* (src/freesynth.h): TYPE, WAVE, EDIT1, EDIT2, GLIDE, LEVEL on knobs B C E F G H; knob A stays TUNE.
   A second page follows it (a canvas page): the names of the type and its wave, or the sample of a type that plays one.
   The track's own FLTR, AMP and LFO pages shape the voice after the oscillator, as on a sample. The DSP is src/dsp/freesynth.s.
   PCM+COMB and PCM+WS play an entry of the module's sample pool (16 entries, <dk/sample/pool.h>): WAVE 0 .. 15 picks it. A click on WAVE
   (either page) opens the pool list, as the sample slot does: YES on an entry opens the file browser, YES on a file loads it, sets WAVE to
   the entry and returns to the page. */
#include <dk/core/mem.h>
#include <dk/core/module.h>
#include <dk/page/gen/page_consts.h>
#include <dk/page/page.h>
#include <dk/page/preset_list.h>
#include <dk/platform/declaration.h>
#include <dk/platform/files.h>
#include <dk/platform/parameters.h>
#include <dk/platform/settings.h>
#include <dk/platform/sub_canvas.h>
#include <dk/platform/ui.h>
#include <dk/sample/gen/imports.h>
#include <dk/sample/picker.h>
#include <dk/sample/pool.h>
#include <dk/ui/components/waveform.h>
#include <dk/ui/widgets/slot.h>
#include <dk_glyphs.h>
#include "freesynth.h"

static dk_sample_pool *g_pool;
static dk_sample_peak *
    peaks; /* the overview of the shown entry (page 2): DK_SAMPLE_PEAK_BINS bins, taken on the first draw */
static int32_t peak_count;
static uint32_t peak_slot = DK_SAMPLE_POOL_ENTRIES, peak_token, peak_failed[DK_SAMPLE_POOL_ENTRIES];

/* the names page 2 shows, in the order of the table in src/freesynth.h (the DSP's own order and limits) */
static const char *const type_names[FS_TYPES] = {
    "WAVE FORM", "DUAL",     "CHORD",   "UNISON", "RING MOD", "OSC SYNC", "VPM",      "WAVESHAPER",
    "CROSS MOD", "ADDITIVE", "FORMANT", "COMB",   "NOISE",    "PCM+COMB", "AUDIO IN", "PCM+WS"};
static const char *const wave_names[] = {"SAW", "SQUARE", "TRI", "SIN", "NOISE"};
static const char *const pulse_names[] = {"SAW", "PULSE", "TRI",
                                          "SIN"}; /* types whose square has a width */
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
static const wave_list wave_lists[FS_TYPES] = {{pulse_names, 0, 4, 0},          /* WAVE FORM */
                                               {wave_names, wave_names, 4, 5},  /* DUAL */
                                               {wave_names, 0, 4, 0},           /* CHORD */
                                               {wave_names, voice_names, 4, 4}, /* UNISON */
                                               {wave_names, wave_names, 4, 5},  /* RING MOD */
                                               {pulse_names, 0, 4, 0},          /* OSC SYNC */
                                               {wave_names, 0, 4, 0},           /* VPM */
                                               {shaper_names, 0, 2, 0},         /* WS */
                                               {wave_names, wave_names, 4, 5},  /* CROSS MOD */
                                               {wave_names, 0, 4, 0},           /* ADDITIVE */
                                               {no_waves, 0, 1, 0},             /* FORMANT */
                                               {wave_names, 0, 5, 0},           /* COMB */
                                               {no_waves, 0, 1, 0},             /* NOISE */
                                               {no_waves, 0, 1, 0},             /* PCM+COMB */
                                               {no_input, 0, 1, 0},             /* AUDIO IN */
                                               {no_waves, 0, 1, 0}};            /* PCM+WS */
static const char *const chord_names[] = {"MAJOR", "6TH",  "7TH",   "MAJ7", "M7(B5) A", "MINOR",
                                          "MIN6",  "MIN7", "MMAJ7", "DIM",  "DIM7",     "M7(B5)",
                                          "AUG",   "AUG7", "SUS4",  "SUS7"};

static unsigned unit(int32_t raw)
{
    unsigned v = raw <= 0 ? 0 : (unsigned)raw >> 8;
    return v > 127 ? 127 : v;
}

static int is_pcm(const dk_page_state *f)
{
    unsigned type = unit(f->word_values[FS_P_TYPE]);
    return type == 13 || type == 15;
}

/* The pool entry WAVE selects: the DSP clamps a WAVE above the pool to its last entry. */
static unsigned wave_slot(const dk_page_state *f)
{
    unsigned v = unit(f->word_values[FS_P_WAVE]);
    return v > DK_SAMPLE_POOL_ENTRIES - 1 ? DK_SAMPLE_POOL_ENTRIES - 1 : v;
}

static dk_slot_state sample_state(unsigned slot, dk_sample_info *info)
{
    int status;
    if (g_pool && dk_sample_pool_info(g_pool, slot, info) == 0)
        return DK_SLOT_READY;
    status = g_pool ? dk_sample_pool_status(g_pool, slot) : DK_SAMPLE_UNUSED;
    return status == DK_SAMPLE_UNUSED ? DK_SLOT_EMPTY
           : status < 0               ? DK_SLOT_MISSING
                                      : DK_SLOT_LOADING;
}

static int frame_ok(const dk_page_state *f)
{
    return f->version == 1 && f->size >= sizeof(*f) && f->track < 16 &&
           f->word_count >= FS_P_LEVEL + 1;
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

static unsigned at_most(unsigned v, unsigned last)
{
    return v > last ? last : v;
}

/* The wave WAVE picks for a type without a sample; a WAVE above the type's list is its last, as in the DSP. */
static void wave_draw(const dk_canvas *c, int x, int y, unsigned type, unsigned wave)
{
    const wave_list *l = &wave_lists[type];
    if (!l->second) {
        c->text(c, x, y, l->names[at_most(wave, l->count - 1u)]);
        return;
    }
    wave = at_most(wave, (unsigned)l->count * l->seconds - 1u);
    c->text(c, x, y, l->names[wave / l->seconds]);
    c->text(c, x + 36, y, l->second[wave % l->seconds]);
}

/* Page 2 of PCM+COMB and PCM+WS: the pool entry WAVE picks (dotted: empty) and the whole sample, which loops from start to end. */
static void sample_draw(const dk_canvas *c, const dk_page_state *f)
{
    dk_sample_info info;
    dk_sub_canvas box = dk_canvas_sub(c, 0, 22, 99, 20);
    uint32_t frames = 127;
    unsigned bins = 0;
    unsigned slot = wave_slot(f);
    dk_slot_state state = sample_state(slot, &info);
    if (state == DK_SLOT_READY) {
        frames = info.frames ? info.frames : 1;
        if (slot != peak_slot || info.token != peak_token) {
            peak_slot = slot;
            peak_token = info.token;
            peak_count = 0;
        }
        if (!peaks)
            peaks = dk_alloc(DK_SAMPLE_PEAK_BINS * sizeof(*peaks));
        if (peaks && peak_count <= 0 && peak_failed[slot] != info.token) {
            peak_count = dk_sample_pool_peaks(g_pool, slot, info.token, peaks,
                                              DK_SAMPLE_PEAK_BINS * sizeof(*peaks));
            if (peak_count <= 0)
                peak_failed[slot] = info.token;
        }
        if (peak_count > 0)
            bins = (unsigned)peak_count;
    } else {
        peak_slot = DK_SAMPLE_POOL_ENTRIES;
    }
    /* the slot cell, at the top right of the page */
    dk_slot_draw(c, DK_PLACE_TOP_RIGHT, &dk_glyph_play_slot, slot, state, 0);
    /* the whole sample: start 0, end its last frame, the overview peaks when they are there */
    dk_waveform_view w = dk_waveform_view_make();
    w.status = state == DK_SLOT_READY   ? DK_WAVEFORM_READY
               : state == DK_SLOT_LOADING ? DK_WAVEFORM_LOADING
                                          : DK_WAVEFORM_EMPTY;
    w.frames = frames;
    w.window = (dk_frame_window){0, frames, 99};
    w.start_frame = 0;
    w.end_frame = frames - 1;
    w.active = DK_RANGE_START;
    w.overview = bins ? peaks : 0;
    w.bins = bins;
    dk_waveform_draw(&box.canvas, &w, 0);
}

/* Page 2: the names of TYPE (B) and WAVE (C), of the chord (EDIT1) for CHORD, the sample for a type that plays one; then EDIT1 at E,
   EDIT2 at F, GLIDE at G, LEVEL at H. */
static void page_draw(void *arg, const dk_canvas *canvas, const dk_page_state *state)
{
    (void)arg;
    if (!frame_ok(state))
        return;
    unsigned type = at_most(unit(state->word_values[FS_P_TYPE]), FS_TYPES - 1);
    number(canvas, 2, 6, type);
    canvas->text(canvas, 16, 6, type_names[type]);
    if (is_pcm(state)) {
        sample_draw(canvas, state);
    } else {
        canvas->text(canvas, 2, 20, "WAVE");
        wave_draw(canvas, 30, 20, type, unit(state->word_values[FS_P_WAVE]));
        if (type == 2) {
            canvas->text(canvas, 2, 32, "CHORD");
            canvas->text(canvas, 30, 32, chord_names[unit(state->word_values[FS_P_EDIT1]) / 8]);
        }
    }
    canvas->text(canvas, 5, 52, "ED1");
    number(canvas, 7, 46, unit(state->word_values[FS_P_EDIT1]));
    canvas->text(canvas, 30, 52, "ED2");
    number(canvas, 32, 46, unit(state->word_values[FS_P_EDIT2]));
    canvas->text(canvas, 55, 52, "GLID");
    number(canvas, 58, 46, unit(state->word_values[FS_P_GLIDE]));
    canvas->text(canvas, 81, 52, "LEV");
    number(canvas, 83, 46, unit(state->word_values[FS_P_LEVEL]));
}

/* The canvas page has no local controls of its own: every turn is a bound parameter. */
static void no_event(void *arg, const dk_input_event *event, const dk_page_state *state)
{
    (void)arg;
    (void)event;
    (void)state;
}

static dk_ui *g_ui;
static uint32_t
    click_track; /* the track of the page the WAVE click came from: where the pick sets WAVE */

static void wave_pick(void *arg, int32_t index)
{
    dk_param_id p;
    int32_t rc;
    (void)arg;
    if (dk_param_find("alexdorfler/freesynth", "wave", &p) != DK_OK)
        return;
    rc = dk_param_turn(p, click_track, index << 8);
    if (rc == DK_E_HELD)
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
    {"FAT SAW", {3, 1, 40, 64, 0, 100}},      {"FIFTH LEAD", {0, 1, 50, 91, 20, 75}},
    {"OCTAVE BASS", {1, 1, 64, 17, 0, 100}},  {"MINOR CHORD", {2, 0, 40, 64, 0, 90}},
    {"MAJ7 PAD", {2, 2, 24, 80, 0, 100}},     {"RING BELL", {4, 18, 100, 83, 0, 100}},
    {"SYNC SCREAM", {5, 0, 30, 70, 0, 100}},  {"VPM KEYS", {6, 3, 40, 54, 0, 100}},
    {"GROWL", {7, 0, 80, 64, 0, 100}},        {"CROSS METAL", {8, 3, 70, 90, 0, 100}},
    {"ADD ORGAN", {9, 3, 54, 73, 0, 100}},    {"FORMANT VOX", {10, 0, 60, 70, 0, 80}},
    {"COMB STRING", {11, 0, 110, 0, 0, 100}}, {"WIND", {12, 0, 10, 40, 0, 100}},
    {"SUB GLIDE", {0, 3, 0, 64, 60, 100}},    {"DETUNE DUAL", {1, 0, 64, 65, 0, 100}},
    {"ACID SAW", {0, 0, 20, 64, 30, 100}},    {"THIN PULSE", {0, 1, 90, 64, 0, 90}},
    {"HOOVER", {3, 1, 90, 64, 40, 100}},      {"SINE UNISON", {3, 13, 30, 64, 0, 100}},
    {"SEVENTH CHORD", {2, 0, 16, 64, 0, 90}}, {"SUS CHORD", {2, 1, 112, 90, 0, 85}},
    {"DIM STAB", {2, 0, 72, 40, 0, 90}},      {"RING LOW", {4, 3, 70, 40, 0, 100}},
    {"SYNC SWEEP", {5, 1, 60, 40, 0, 80}},    {"VPM BASS", {6, 0, 45, 54, 0, 100}},
    {"SOFT FOLD", {7, 1, 40, 64, 0, 100}},    {"CROSS BELL", {8, 18, 90, 100, 0, 100}},
    {"ADD BRIGHT", {9, 0, 54, 65, 0, 100}},   {"ADD BELL", {9, 3, 63, 80, 0, 100}},
    {"COMB BELL", {11, 1, 100, 31, 0, 127}},  {"NOISE SNARE", {12, 0, 0, 90, 0, 100}},
    {"SQUARE BASS", {0, 1, 0, 64, 0, 100}},   {"TRI LEAD", {0, 2, 30, 111, 15, 90}},
    {"BREATHY SAW", {1, 4, 40, 64, 0, 100}},  {"SQUARE OCTAVES", {1, 6, 64, 17, 0, 100}},
    {"MAJOR STAB", {2, 1, 0, 64, 0, 90}},     {"MIN7 PAD", {2, 2, 60, 80, 0, 100}},
    {"AUG RISE", {2, 0, 100, 64, 0, 90}},     {"UNI SQUARE", {3, 5, 40, 64, 0, 100}},
    {"UNI TRI PAD", {3, 9, 30, 64, 0, 100}},  {"RING TRI", {4, 12, 90, 91, 0, 100}},
    {"SYNC PULSE", {5, 1, 30, 100, 0, 90}},   {"VPM BELL", {6, 3, 60, 100, 0, 100}},
    {"HARD FOLD", {7, 1, 90, 64, 0, 100}},    {"CROSS BASS", {8, 13, 40, 17, 0, 100}},
    {"COMB PLUCK", {11, 4, 100, 40, 0, 100}}, {"NOISE HAT", {12, 0, 0, 120, 0, 90}}};
#define FS_PRESETS (int32_t)(sizeof presets / sizeof presets[0])

static const char *preset_name(int32_t i)
{
    return presets[i].name;
}

/* The ids of the six parameters, in the order of FS_P_*: a preset sets every control. */
static const char *const preset_ids[6] = {"type", "wave", "edit1", "edit2", "glide", "level"};

static void preset_pick(int32_t index)
{
    for (uint32_t w = 0; w < 6; w++) {
        dk_param_id p;
        if (dk_param_find("alexdorfler/freesynth", preset_ids[w], &p) == DK_OK)
            dk_param_turn(p, click_track, (int32_t)presets[index].value[w] << 8);
    }
}

static dk_preset_list preset_list =
    DK_PRESET_LIST("FREESYNTH PRESET", FS_PRESETS, preset_name, preset_pick);

static void type_click(void *arg, uint32_t track, int32_t value)
{
    (void)arg;
    (void)value;
    click_track = track;
    dk_preset_list_open(&preset_list);
}

static void wave_click(void *arg, uint32_t track, int32_t value)
{
    int32_t raw;
    (void)arg;
    (void)value;
    click_track = track;
    raw = -1; /* no WAVE yet (or the parameter cannot be read): the picker opens on its first entry */
    {
        dk_param_id p;
        int32_t v;
        if (dk_param_find("alexdorfler/freesynth", "wave", &p) == DK_OK &&
            dk_param_get(p, track, &v) == DK_OK && v >= 0)
            raw = v >> 8;
    }
    if (raw > (int32_t)DK_SAMPLE_POOL_ENTRIES - 1)
        raw = (int32_t)DK_SAMPLE_POOL_ENTRIES -
              1; /* a WAVE above the pool picks its last entry, as the DSP does */
    dk_sample_picker_open_pool(raw, wave_pick, 0);
}

static int32_t init(dk_module_ctx *ctx)
{
    dk_sample_pool *pool;
    dk_files *files;
    dk_settings *settings;
    int32_t r;

    r = dk_sample_pool_open(ctx, &pool);
    if (r != DK_OK)
        return r;
    g_pool = pool;
    /* the picker is optional: when it cannot start, a click on WAVE does nothing. Without settings it does not keep the pool list. */
    if (dk_settings_open(ctx, &settings) != DK_OK)
        settings = 0;
    dk_preset_list_init(ctx, &preset_list);
    if (dk_files_open(ctx, &files) == DK_OK && dk_ui_open(ctx, &g_ui) == DK_OK)
        dk_sample_picker_init(pool, files, g_ui, settings);
    return DK_OK;
}

static void fini(dk_module_ctx *ctx)
{
    (void)ctx;
    dk_sample_picker_fini();
    dk_preset_list_fini(&preset_list);
    g_ui = 0;
    g_pool = 0;
    if (peaks)
        dk_free(peaks);
    peaks = 0;
    peak_count = 0;
    peak_slot = DK_SAMPLE_POOL_ENTRIES;
}

const dk_module_def dk_module = {.init = init, .fini = fini};

/* the places of the parameters in the table below, for the binds of the canvas page */
enum { AT_TYPE, AT_WAVE, AT_EDIT1, AT_EDIT2, AT_GLIDE, AT_LEVEL };

const dk_machine_def dk_module_machines[] = {
    {.size = sizeof(dk_machine_def),
     .id = "freesynth",
     .label = "Freesynth",
     .short_label = "FSYN"},
};
const uint32_t dk_module_machines_count = sizeof dk_module_machines / sizeof dk_module_machines[0];

/* DK_ROW_FADER on every parameter: a fader is an LFO destination on the MOD page, the plain encoder is not (finding 196).
   The words are in the order of FS_P_* (src/freesynth.h). */
const dk_parameter_def dk_module_parameters[] = {
    {.size = sizeof(dk_parameter_def),
     .id = "type",
     .unit = "freesynth",
     .label = "Type",
     .short_label = "TYPE",
     .glyph = &dk_glyph_osc_type_name, /* the type's name in place of the knob */
     .max = (FS_TYPES - 1) << 8,
     .def = FS_D_TYPE << 8,
     .feel = DK_ROW_FADER,
     .on_click = type_click}, /* a click lists the presets */
    {.size = sizeof(dk_parameter_def),
     .id = "wave",
     .unit = "freesynth",
     .label = "Wave",
     .short_label = "WAVE",
     .max = (FS_WAVES - 1) << 8,
     .def = FS_D_WAVE << 8,
     .feel = DK_ROW_FADER,
     .on_click = wave_click}, /* a click opens the pool list */
    {.size = sizeof(dk_parameter_def),
     .id = "edit1",
     .unit = "freesynth",
     .label = "Edit 1",
     .short_label = "ED1",
     .max = 127 << 8,
     .def = FS_D_EDIT1 << 8,
     .feel = DK_ROW_FADER},
    {.size = sizeof(dk_parameter_def),
     .id = "edit2",
     .unit = "freesynth",
     .label = "Edit 2",
     .short_label = "ED2",
     .max = 127 << 8,
     .def = FS_D_EDIT2 << 8,
     .feel = DK_ROW_FADER},
    {.size = sizeof(dk_parameter_def),
     .id = "glide",
     .unit = "freesynth",
     .label = "Glide",
     .short_label = "GLID",
     .max = 127 << 8,
     .def = FS_D_GLIDE << 8,
     .feel = DK_ROW_FADER},
    {.size = sizeof(dk_parameter_def),
     .id = "level",
     .unit = "freesynth",
     .label = "Level",
     .short_label = "LEV",
     .max = 127 << 8,
     .def = FS_D_LEVEL << 8,
     .feel = DK_ROW_FADER},
};
const uint32_t dk_module_parameters_count =
    sizeof dk_module_parameters / sizeof dk_module_parameters[0];

/* Page 2, after the knob page (whose title and tab are the machine's labels): TYPE B, WAVE C, EDIT1 E, EDIT2 F, GLIDE G, LEVEL H
   (the same words as page 1). */
const dk_page_def dk_module_pages[] = {
    {.size = sizeof(dk_page_def),
     .unit = "freesynth",
     .label = "Freesynth WAVE",
     .short_label = "FSYN",
     .draw = page_draw,
     .input = no_event,
     .binds = {[1] = {DK_BIND_PARAM, AT_TYPE},
               [2] = {DK_BIND_PARAM, AT_WAVE},
               [4] = {DK_BIND_PARAM, AT_EDIT1},
               [5] = {DK_BIND_PARAM, AT_EDIT2},
               [6] = {DK_BIND_PARAM, AT_GLIDE},
               [7] = {DK_BIND_PARAM, AT_LEVEL}}},
};
const uint32_t dk_module_pages_count = sizeof dk_module_pages / sizeof dk_module_pages[0];