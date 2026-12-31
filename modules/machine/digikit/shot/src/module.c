/* The machine of digikit/shot, declared by tables, the same on every device: the machine `shot` plays a sample of its pool, with five
   parameters shown through a knob page and two canvas pages. The voice is chosen by the capability of the device when the module is packed: the
   SHARC voice (src/voice/dsp/shot.s, stereo) or the peer voice (src/voice/peer/shot.c, mono); src/voice/shot_voice.h is what they share.
   The parameter words (src/shot_params.h) are shared with both.
   src/pages.c draws the two canvas pages; src/sample_view.c reads the pool slot they show.
   The pool (16 entries) is the runtime's per-module table (<dk/sample/pool.h>); SMP picks the entry of a note. The module only plays;
   files are loaded into pool slots by the picker (the SMP click list) through the runtime. */
#include <dk/platform/declaration.h>
#include <dk/platform/parameters.h>
#include <dk/sample/picker.h>
#include "shot.h"
#include "shot_play.h"
#include <dk_glyphs.h>

sample_view shot_samples;
static dk_ui *g_ui;
static uint32_t
    click_track; /* the track of the page the SMP click came from: where the pick sets SMP */

static void shot_smp_click(void *arg, uint32_t track, int32_t value);

/* The page callbacks of src/pages.c take no state: these adapt them to dk_page_draw_fn and dk_page_input_fn. */
static void controls_draw(void *arg, const dk_canvas *c, const dk_page_state *f)
{
    (void)arg;
    shot_controls_draw(c, f);
}

static void range_draw(void *arg, const dk_canvas *c, const dk_page_state *f)
{
    (void)arg;
    shot_range_draw(c, f);
}

static void range_input(void *arg, const dk_input_event *event, const dk_page_state *state)
{
    (void)arg;
    shot_range_input(event, state);
}

const dk_machine_def dk_module_machines[] = {
    {.size = sizeof(dk_machine_def), .id = "shot", .label = "SHOT", .short_label = "SHT"},
};
const uint32_t dk_module_machines_count = sizeof dk_module_machines / sizeof dk_module_machines[0];

/* SMP: the pool entry that plays, 0 .. 15 (turn: steps through the pool; p-lockable; a modulated word above 15 selects 15; an empty entry plays the nearest published one below it, else above).
   START and END: 0 .. 127 spread over the whole sample (127 is its last frame boundary). PLAY: 0 REV, 6 REV.L, 7 FWD.L, 3 FWD (default); the .L loops go from
   LOOP to END with the fade of XFD; 1 and 2 are the loops of older sounds (src/shot_play.h; the glyph is the stock PLAY knob on the Digitakt II).
   PITCH: 64 is the played note unchanged, each unit is 0.375 semitones, so 0 .. 127 is -24 .. +23.6 semitones.
   The words are in the order of SHOT_P_*: SMP, START, END, PLAY, PITCH, LOOP, XFD. */
const dk_parameter_def dk_module_parameters[] = {
    {.size = sizeof(dk_parameter_def),
     .id = "smp",
     .unit = "shot",
     .label = "Sample",
     .short_label = "SMP",
     .glyph = &dk_glyph_play_sample,
     .max = 15 << 8,
     .def = SHOT_D_SMP << 8,
     /* the stock sample-slot turn: one entry for about 4 counts, with its lockout */
     .feel = DK_ROW_SLOT,
     .flags = DK_PARAM_LATCHED,
     .on_click = shot_smp_click},
    {.size = sizeof(dk_parameter_def),
     .id = "start",
     .unit = "shot",
     .label = "Start",
     .short_label = "START",
     .glyph = &dk_glyph_play_start_knob,
     .max = 127 << 8,
     .def = SHOT_D_START << 8},
    /* START and END stop SHOT_MIN_GAP_RAW apart on every page and for every knob; a p-lock turn stays with the stock firmware (dk_parameter_def `above`) */
    {.size = sizeof(dk_parameter_def),
     .id = "end",
     .unit = "shot",
     .label = "End",
     .short_label = "END",
     .glyph = &dk_glyph_play_end_knob,
     .max = 127 << 8,
     .def = SHOT_D_END << 8,
     .above = "start",
     .min_gap = SHOT_MIN_GAP_RAW},
    /* The knob offers REV, REV.L, FWD.L and FWD, the loops as those that use LOOP and XFD. The two loops of older sounds are retired: they play as before, and a turn of
       PLAY, LOOP or XFD goes on to the new ones (src/shot_play.h). */
    {.size = sizeof(dk_parameter_def),
     .id = "play",
     .unit = "shot",
     .label = "Play",
     .short_label = "PLAY",
     .glyph = &dk_glyph_play_mode,
     .max = SHOT_PLAY_FWD_LOOP_PLUS << 8,
     .def = SHOT_D_PLAY << 8,
     .offered =
         DK_OFFERED(SHOT_PLAY_REV, SHOT_PLAY_REV_LOOP_PLUS, SHOT_PLAY_FWD_LOOP_PLUS, SHOT_PLAY_FWD),
     /* 4 and 5 play as FWD (src/shot_play.h), so a turn goes on from there */
     .retired = DK_RETIRED(SHOT_PLAY_REV_LOOP, SHOT_PLAY_REV_LOOP_PLUS) |
                DK_RETIRED(SHOT_PLAY_FWD_LOOP, SHOT_PLAY_FWD_LOOP_PLUS) |
                DK_RETIRED(4, SHOT_PLAY_FWD) | DK_RETIRED(5, SHOT_PLAY_FWD),
     .feel = DK_ROW_PLAY},
    /* A device with a stock TUNE knob shows this param on it, once; the voice then reads PITCH neutral and the stock TUNE is folded into the note. */
    {.size = sizeof(dk_parameter_def),
     .id = "pitch",
     .unit = "shot",
     .label = "Pitch",
     .short_label = "TUNE",
     .glyph = &dk_glyph_widget_tune,
     .max = 127 << 8,
     .def = SHOT_D_PITCH << 8,
     .role = DK_ROLE_TUNE},
    /* LOOP: where the loop begins, 0 or before START means at START. XFD: the length of the fade, 127 is half of the loop. Only the loops that use them hear them
       (src/shot_play.h). */
    {.size = sizeof(dk_parameter_def),
     .id = "loop",
     .unit = "shot",
     .label = "Loop start",
     .short_label = "LOOP",
     .glyph = &dk_glyph_play_loop_knob,
     .max = 127 << 8,
     .def = SHOT_D_LOOP << 8,
     /* LEV stays the track's level: LOOP and XFD go to words 29 and 30 on the Digitakt II */
     .flags = DK_PARAM_KEEPS_LEVEL,
     .depends = "play"},
    {.size = sizeof(dk_parameter_def),
     .id = "xfd",
     .unit = "shot",
     .label = "Crossfade",
     .short_label = "XFD",
     .glyph = &dk_glyph_play_crossfade,
     .max = 127 << 8,
     .def = SHOT_D_XFD << 8,
     .flags = DK_PARAM_KEEPS_LEVEL,
     .depends = "play"},
};
const uint32_t dk_module_parameters_count =
    sizeof dk_module_parameters / sizeof dk_module_parameters[0];

/* the places of the parameters in the table above, for the binds of the pages */
enum { AT_SMP, AT_START, AT_END, AT_PLAY, AT_PITCH, AT_LOOP, AT_XFD };

const dk_page_def dk_module_pages[] = {
    {.size = sizeof(dk_page_def),
     .unit = "shot",
     .label = "SHOT",
     .short_label = "SHT",
     .flags = DK_PAGE_STOCK_OVERLAY,
     .draw = controls_draw,
     .input = range_input,
     .binds = {[0] = {DK_BIND_PARAM, AT_PITCH},
               [1] = {DK_BIND_PARAM, AT_PLAY},
               [3] = {DK_BIND_PARAM, AT_SMP},
               [SHOT_WAVE_SLOT_START] = {DK_BIND_PARAM, AT_START},
               [SHOT_WAVE_SLOT_LOOP] = {DK_BIND_PARAM, AT_LOOP},
               [SHOT_WAVE_SLOT_XFD] = {DK_BIND_PARAM, AT_XFD},
               [SHOT_WAVE_SLOT_END] = {DK_BIND_PARAM, AT_END}}},
    {.size = sizeof(dk_page_def),
     .unit = "shot",
     .label = "SHOT WAVE",
     .short_label = "SHT",
     .flags = DK_PAGE_WIDE_CANVAS | DK_PAGE_PLAYHEAD,
     .draw = range_draw,
     .input = range_input,
     .binds = {[SHOT_WAVE_SLOT_ZOOM] = {DK_BIND_LOCAL, 0},
               [SHOT_WAVE_SLOT_START] = {DK_BIND_PARAM, AT_START},
               [SHOT_WAVE_SLOT_LOOP] = {DK_BIND_PARAM, AT_LOOP},
               [SHOT_WAVE_SLOT_XFD] = {DK_BIND_PARAM, AT_XFD},
               [SHOT_WAVE_SLOT_END] = {DK_BIND_PARAM, AT_END}}},
};
const uint32_t dk_module_pages_count = sizeof dk_module_pages / sizeof dk_module_pages[0];

static int32_t init(dk_module_ctx *ctx)
{
    dk_sample_pool *pool;
    dk_files *files;
    dk_settings *settings;
    int32_t r;

    shot_range_init();

    r = dk_sample_pool_open(ctx, &pool);
    if (r != DK_OK)
        return r;
    sample_view_init(&shot_samples, pool);
    /* the picker is optional: when it cannot start, a click on SMP does nothing. Without settings it does not keep the pool list. */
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
    sample_view_init(&shot_samples, 0);
}

const dk_module_def dk_module = {.init = init, .fini = fini};

/* The pick: SMP of the clicked track becomes the pool index (raw = unit * 256), set as a turn of the knob (live recording locks it on the step). The lists
   have closed, the page is on top. A refusal shows on the page, not in a dialog. */
static void smp_pick(void *arg, int32_t index)
{
    dk_param_id smp;
    int32_t rc;
    (void)arg;
    rc = dk_param_find("digikit/shot", "smp", &smp);
    if (rc == DK_OK)
        rc = dk_param_turn(smp, click_track, index << 8);
    if (rc == DK_E_HELD)
        dk_ui_toast(g_ui, "RELEASE KEY TO SET SMP");
    else if (rc != DK_OK)
        dk_ui_toast(g_ui, "SMP NOT SET");
}

/* Click on SMP at D (release without a turn on the custom SHOT page): the runtime's page hook calls this in the UI task with the track of the page and
   the SMP value the page shows. It opens the slot list over the page (sdk/src/sample/picker.c) with that value marked and the cursor on it. YES on a slot that
   holds a sample selects it; YES on an empty slot opens the file browser for it and YES on a file loads it into that slot; either sets SMP to the slot and
   returns to the page in one step (docs/design/ui-rules.md); RIGHT, REPLACE opens the browser for a slot in use; NO goes back one level. */
static void shot_smp_click(void *arg, uint32_t track, int32_t value)
{
    (void)arg;
    click_track = track;
    dk_sample_picker_open_pool(value < 0 ? -1 : value >> 8, smp_pick, 0);
}
