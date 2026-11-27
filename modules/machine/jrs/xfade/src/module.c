/* The machine of jrs/xfade (a fork of digikit's SHOT machine), declared by builder calls in init: one stereo machine `xfade` that plays a sample of its
   pool with crossfaded loops and a time stretch, with six parameters shown through a knob page and two canvas pages.
   The DSP symbols are in src/dsp/xfade.s; the parameter words (src/xfade_params.h) are shared with it.
   src/pages.c draws the two canvas pages; src/sample_view.c reads the pool slot they show; src/samp_list.c is the SAMP list.
   The pool (16 entries) is the runtime's per-module table (<dk/sample/pool.h>); SAMP picks the entry of a note. The module only plays;
   files are loaded into pool slots by the picker (FUNC + YES in the SAMP list) through the runtime. */
#include <dk/sample/picker.h>
#include "xfade.h"
#include "samp_list.h"
#include "module_ids.h"

sample_view xfade_samples;

static void xfade_samp_click(void *arg, uint32_t track);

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
    dk_ui *ui = 0;
    int32_t r;

    dk_machine *m = dk_module_ctx_add_machine(ctx, DK_MACHINE_ID_XFADE, "XFADE", "XFAD");
    /* The SRC page follows the stock one-shot: A TUNE, B PLAY, C XFD, D SAMP, E STRT, F LEN, G SPEED, H LEV.
       TUNE is the stock tune of knob A, folded into the voice's pitch by the adapter (the DSP reads only the pitch); both canvas pages bind
       it with dk_page_bind_stock (stock_tune.h; without it A shows the rest value and does nothing, README.md).
       PLAY: 0 REV, 1 REV.L, 2 FWD.L, 3 FWD (default), the stock glyph and order; .L loops STRT .. STRT + LEN.
       XFD: 0 .. 127 is a crossfade of 0 to half the loop at the loop point (src/dsp/xfade.s).
       SAMP: the pool entry that plays, 0 .. 15, shown as 1 .. 16 (a turn steps through the pool; p-lockable; a click opens the SAMP list).
       STRT and LEN: 0 .. 127 spread over the whole sample; the end is STRT + LEN, clamped to the sample's end (as stock); a turn applies at
       the loop point. SPEED: 64 is 0, no time stretch; 64 + v is the time at 2^(v / 32) with the pitch kept, shown -64 .. +63.
       LEV: the track level (drawn like stock; the word on knob 7 fixes the track's level).
       The words are in the order of XFADE_P_*: PLAY, XFD, STRT, LEN, SPEED, SAMP. */
    dk_page *knobs = dk_machine_add_page(m, "XFADE", "XFAD");
    dk_param *play = dk_page_add_param(knobs, "Play", "PLAY", 3);
    dk_param_range(play, 0, 3);
    dk_param_glyph(play, DK_GLYPH_PLAY);
    dk_param *xfd = dk_page_add_param(knobs, "Crossfade", "XFD", 0);
    dk_param *start = dk_page_add_param(knobs, "Start", "STRT", 0);
    dk_param *len = dk_page_add_param(knobs, "Length", "LEN", 127);
    dk_param *speed = dk_page_add_param(knobs, "Speed", "SPD", XFADE_SPEED_ZERO);
    dk_param *samp = dk_page_add_param(knobs, "Sample", "SAMP", 0);
    dk_param_range(samp, 0, 15);
    dk_param_latched(samp);
    dk_param_on_click(samp, xfade_samp_click, 0);

    dk_page *controls = dk_machine_add_page(m, "XFADE", "XFAD");
    dk_page_canvas(controls, DK_PAGE_STOCK_OVERLAY, controls_draw, range_event, 0);
    xfade_stock_tune_bind(controls);
    dk_page_bind(controls, play, 1);
    dk_page_bind(controls, xfd, 2);
    dk_page_bind(controls, samp, 3);
    dk_page_bind(controls, start, 4);
    dk_page_bind(controls, len, 5);
    dk_page_bind(controls, speed, 6);

    dk_page *wave = dk_machine_add_page(m, "XFADE WAVE", "XFAD");
    dk_page_canvas(wave, DK_PAGE_WIDE_CANVAS, range_draw, range_event, 0);
    xfade_stock_tune_bind(wave);
    dk_page_bind(wave, play, 1);
    dk_page_bind(wave, xfd, 2);
    dk_page_bind(wave, samp, 3);
    dk_page_bind(wave, start, 4);
    dk_page_bind(wave, len, 5);
    dk_page_bind(wave, speed, 6);
    dk_page_bind_local(wave, 0, 7);

    r = dk_sample_pool_open(ctx, &pool);
    if (r != DK_OK)
        return r;
    sample_view_init(&xfade_samples, pool);
    /* the picker and the list are optional: when they cannot start, a click on SAMP does nothing. Without settings the picker does not
       keep the pool list. */
    if (dk_settings_open(ctx, &settings) != DK_OK)
        settings = 0;
    if (dk_files_open(ctx, &files) == DK_OK && dk_ui_open(ctx, &ui) == DK_OK)
        dk_sample_picker_init(pool, files, ui, settings);
    else
        ui = 0;
    samp_list_init(pool, ui);
    xfade_playhead_open(ctx); /* optional: without core/dsp-link page 2 draws no playhead */
    return DK_OK;
}

static void fini(dk_module_ctx *ctx)
{
    (void)ctx;
    samp_list_fini();
    dk_sample_picker_fini();
    xfade_playhead_close();
    sample_view_init(&xfade_samples, 0);
}

const dk_module_def dk_module = {.init = init, .fini = fini};

/* Click on SAMP at D (release without a turn): the runtime's page hook calls this in the UI task with the track of the page. The SAMP list
   (src/samp_list.c) opens over the page in the click flow, so its YES can set SAMP. */
static void xfade_samp_click(void *arg, uint32_t track)
{
    (void)arg;
    samp_list_open(track);
}
