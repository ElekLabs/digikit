/* The machine of jrs/xfade (a fork of digikit's SHOT machine), declared by builder calls in init: one stereo machine `xfade` that plays a sample of its
   pool with a crossfaded forward loop, with six
   parameters shown through a knob page and two canvas pages.
   The DSP symbols are in src/dsp/xfade.s; the parameter words (src/xfade_params.h) are shared with it.
   src/pages.c draws the two canvas pages; src/sample_view.c reads the pool slot they show.
   The pool (16 entries) is the runtime's per-module table (<dk/sample/pool.h>); SMP picks the entry of a note. The module only plays;
   files are loaded into pool slots by the picker (the SMP click list) through the runtime. */
#include <dk/sample/picker.h>
#include "xfade.h"
#include "module_ids.h"

sample_view xfade_samples;
dk_dsp_link *xfade_link; /* the DSP link of the page-2 playhead (0: none) */
static dk_ui *g_ui;
static uint32_t
    click_track; /* the track of the page the SMP click came from: where the pick sets SMP */

static void xfade_smp_click(void *arg, uint32_t track);
static void xfade_play_click(void *arg, uint32_t track);

/* The page callbacks of src/pages.c take no state: these adapt them to dk_page_draw_fn and dk_page_event_fn. */
static void controls_draw(void *arg, const dk_page_frame *f)
{
    (void)arg;
    xfade_controls_draw(f);
}

static void range_draw(void *arg, const dk_page_frame *f)
{
    (void)arg;
    xfade_range_draw(f);
}

static void range_event(void *arg, const dk_page_event *event)
{
    (void)arg;
    xfade_range_event(event);
}

static int32_t init(dk_module_ctx *ctx)
{
    dk_sample_pool *pool;
    dk_files *files;
    dk_settings *settings;
    int32_t r;

    dk_machine *m = dk_module_ctx_add_machine(ctx, DK_MACHINE_ID_XFADE, "XFADE", "XFAD");
    /* The SRC page follows the stock one-shot: A TUNE, B PLAY, C XFD, D SAMP, E STRT, F LEN, G empty, H LEV
       (drawn like stock, showing the track level; a word on knob 7 fixes the track's level, so H does not turn it).
       PLAY: 0 REV, 1 REV.L, 2 FWD.L, 3 FWD (default); .L loops STRT .. STRT + LEN; 4 .. 7 are the same modes with STRETCH on (a click on PLAY
       toggles it; the page draws the stock PLAY icon and an S). With STRETCH on, TUNE changes only the pitch.
       XFD: 0 .. 127 is a crossfade of 0 to half the loop, in FWD.L the audio before STRT fades in at the end, in REV.L the audio after the end fades in near STRT; where
       that is short, the loop's own head (top in REV.L) fades in and the wrap re-enters X frames in. The other modes ignore it.
       STRT and LEN: 0 .. 127 spread over the whole sample; the end is STRT + LEN, clamped to the sample's end (as stock).
       A turn of STRT or LEN applies at the loop point (as stock); the loop is latched per cycle (src/dsp/xfade.s).
       SAMP: the pool entry that plays, 0 .. 15, shown as A1 .. A16 (turn: steps through the pool; p-lockable; an empty entry is silent).
       TUNE: the stock tune glyph; 64 is the played note unchanged, one unit is one semitone, 40 .. 88 is -24 .. +24 semitones.
       The words are in the order of XFADE_P_*: PLAY, XFD, STRT, LEN, SAMP, TUNE. */
    dk_page *knobs = dk_machine_add_page(m, "XFADE", "XFAD");
    dk_param *play = dk_page_add_param(knobs, "Play", "PLAY", 3);
    dk_param_range(play, 0, 7);
    dk_param_on_click(play, xfade_play_click, 0);
    dk_param *xfd = dk_page_add_param(knobs, "Crossfade", "XFD", 0);
    dk_param *start = dk_page_add_param(knobs, "Start", "STRT", 0);
    dk_param *len = dk_page_add_param(knobs, "Length", "LEN", 127);
    dk_param *smp = dk_page_add_param(knobs, "Sample", "SAMP", 0);
    dk_param_range(smp, 0, 15);
    dk_param_latched(smp);
    dk_param_on_click(smp, xfade_smp_click, 0);
    dk_param *pitch = dk_page_add_param(knobs, "Pitch", "TUNE", 64);
    dk_param_range(pitch, 40, 88);
    dk_param_glyph(pitch, DK_GLYPH_TUNE);

    dk_page *controls = dk_machine_add_page(m, "XFADE", "XFAD");
    dk_page_canvas(controls, DK_PAGE_STOCK_OVERLAY, controls_draw, range_event, 0);
    dk_page_bind(controls, pitch, 0);
    dk_page_bind(controls, play, 1);
    dk_page_bind(controls, xfd, 2);
    dk_page_bind(controls, smp, 3);
    dk_page_bind(controls, start, 4);
    dk_page_bind(controls, len, 5);

    dk_page *wave = dk_machine_add_page(m, "XFADE WAVE", "XFAD");
    dk_page_canvas(wave, DK_PAGE_WIDE_CANVAS, range_draw, range_event, 0);
    dk_page_bind(wave, pitch, 0);
    dk_page_bind(wave, play, 1);
    dk_page_bind(wave, xfd, 2);
    dk_page_bind(wave, smp, 3);
    dk_page_bind(wave, start, 4);
    dk_page_bind(wave, len, 5);
    dk_page_bind_local(wave, 0, 6);

    r = dk_sample_pool_open(ctx, &pool);
    if (r != DK_OK)
        return r;
    sample_view_init(&xfade_samples, pool);
    /* the picker is optional: when it cannot start, a click on SMP does nothing. Without settings it does not keep the pool list. */
    if (dk_settings_open(ctx, &settings) != DK_OK)
        settings = 0;
    if (dk_files_open(ctx, &files) == DK_OK && dk_ui_open(ctx, &g_ui) == DK_OK)
        dk_sample_picker_init(pool, files, g_ui, settings);
    /* the playhead is optional: without core/dsp-link page 2 draws none */
    if (dk_dsp_link_open(ctx, &xfade_link) != DK_OK)
        xfade_link = 0;
    return DK_OK;
}

static void fini(dk_module_ctx *ctx)
{
    (void)ctx;
    dk_sample_picker_fini();
    g_ui = 0;
    xfade_link = 0;
    sample_view_init(&xfade_samples, 0);
}

const dk_module_def dk_module = {.init = init, .fini = fini};

/* The pick: SMP of the clicked track becomes the pool index (raw = unit * 256). The lists have closed, the page is on top. A refusal shows on
   the page, not in a dialog. */
static void smp_pick(void *arg, int32_t index)
{
    int32_t rc;
    (void)arg;
    rc = dk_param_set(click_track, XFADE_P_SMP, index << 8);
    if (rc == DK_PARAM_E_HELD)
        dk_ui_toast(g_ui, "RELEASE TRIG TO SET SMP");
    else if (rc < 0)
        dk_ui_toast(g_ui, "SMP NOT SET");
}

/* Click on SMP at D (release without a turn on the custom XFADE page): the runtime's page hook calls this in the UI task with the track of the page.
   It opens the slot list over the page (sdk/src/sample/picker.c) with the current SMP value marked and the cursor on it. YES on a slot opens
   the file browser for it; YES on a file loads it into that slot, sets SMP to the slot and returns to the page in one step
   (docs/design/ui-rules.md); NO goes back one level. */
static void xfade_smp_click(void *arg, uint32_t track)
{
    int32_t raw;
    (void)arg;
    click_track = track;
    raw = dk_param_get(track, XFADE_P_SMP);
    dk_sample_picker_open_pool(DK_PARAM_IS_ERROR(raw) || raw < 0 ? -1 : (int32_t)(raw >> 8),
                               smp_pick, 0);
}

/* Click on PLAY at B: STRETCH on/off (bit 2 of the mode, PLAY 0 .. 3 <-> 4 .. 7). With STRETCH off, TUNE (and the note) change speed and
   pitch together; with it on, the time-stretch reader keeps the speed and they change only the pitch. */
static void xfade_play_click(void *arg, uint32_t track)
{
    int32_t raw, rc;
    (void)arg;
    raw = dk_param_get(track, XFADE_P_PLAY);
    if (DK_PARAM_IS_ERROR(raw) || raw < 0)
        return;
    rc = dk_param_set(track, XFADE_P_PLAY, raw ^ (4 << 8));
    if (rc == DK_PARAM_E_HELD)
        dk_ui_toast(g_ui, "RELEASE TRIG TO SET STRETCH");
}
