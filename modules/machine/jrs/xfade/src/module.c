/* The machine of jrs/xfade (a fork of digikit's SHOT machine), declared by builder calls in init: one stereo machine `xfade` that plays a sample of its
   pool with crossfaded loops and a time stretch, with six parameters shown through a knob page and two canvas pages.
   The DSP symbols are in src/dsp/xfade.s; the parameter words (src/xfade_params.h) are shared with it.
   src/pages.c draws the two canvas pages; src/sample_view.c reads the pool entry page 2 shows (src/stock_view.c keeps the track's stock
   sample in it). Knob D is the track's stock SAMP (src/stock_sample.h): the firmware's own sample list, preview, +Drive and quick assign;
   the DSP plays the stock slot of each note (src/dsp/stock_sample.inc). The module pool (<dk/sample/pool.h>) only mirrors that sample for
   page 2's waveform. */
#include "xfade.h"
#include "module_ids.h"
#include "map.h"

sample_view xfade_samples;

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
    int32_t r;

    dk_machine *m = dk_module_ctx_add_machine(ctx, DK_MACHINE_ID_XFADE, "XFADE", "XFAD");
    /* The SRC page follows the stock one-shot: A TUNE, B PLAY, C XFD, D SAMP, E STRT, F LEN, G SPEED, H LEV.
       TUNE is the stock tune of knob A, folded into the voice's pitch by the adapter (the DSP reads only the pitch); both canvas pages bind
       it with dk_page_bind_stock (stock_tune.h; without it A shows the rest value and does nothing, README.md).
       PLAY: 0 REV, 1 REV.L, 2 FWD.L, 3 FWD (default), the stock glyph and order; .L loops STRT .. STRT + LEN.
       XFD: 0 .. 127 is a crossfade of 0 to half the loop at the loop point (src/dsp/xfade.s).
       SAMP: knob D is the stock SAMP (the track's sample slot, dk_page_bind_stock DK_PAGE_STOCK_SAMPLE): the stock list, preview, +Drive,
       quick assign, p-locks and the LFO's Sample Slot; it has no parameter word.
       STRT and LEN: 0 .. 127 spread over the whole sample; the end is STRT + LEN, clamped to the sample's end (as stock); a turn applies at
       the loop point. SPEED: 64 is 0, no time stretch; 64 + v is the time at 2^(v / 32) with the pitch kept, shown -64 .. +57, in fine steps;
       122 .. 127 lock the loop region to 8, 4, 2, 1, 1/2, 1/4 bars at the tempo, which FUNC + turn snaps to (src/speed.c, xfade_params.h).
       LEV: the stock track level on H.
       The words are in the order of XFADE_P_*: PLAY, XFD, STRT, LEN, SPEED. */
    dk_page *knobs = dk_machine_add_page(m, "XFADE", "XFAD");
    dk_param *play = dk_page_add_param(knobs, "Play", "PLAY", 3);
    dk_param_range(play, 0, 3);
    dk_param_glyph(play, DK_GLYPH_PLAY);
    dk_param *xfd = dk_page_add_param(knobs, "Crossfade", "XFD", 0);
    dk_param *start = dk_page_add_param(knobs, "Start", "STRT", 0);
    dk_param *len = dk_page_add_param(knobs, "Length", "LEN", 127);
    dk_param *speed = dk_page_add_param(knobs, "Speed", "SPD", XFADE_SPEED_ZERO);
    xfade_speed_open(ctx,
                     speed); /* a fine plain turn; FUNC + turn snaps to bar lengths (src/speed.c) */

    dk_page *controls = dk_machine_add_page(m, "XFADE", "XFAD");
    dk_page_canvas(controls, DK_PAGE_STOCK_OVERLAY, controls_draw, range_event, 0);
    xfade_stock_tune_bind(controls);
    xfade_stock_sample_bind(controls);
    dk_page_bind_stock(controls, DK_PAGE_STOCK_LEVEL,
                       7); /* H: the stock LEV widget, as on the stock SRC page */
    dk_page_bind(controls, play, 1);
    dk_page_bind(controls, xfd, 2);
    dk_page_bind(controls, start, 4);
    dk_page_bind(controls, len, 5);
    dk_page_bind(controls, speed, 6);

    dk_page *wave = dk_machine_add_page(m, "XFADE WAVE", "XFAD");
    dk_page_canvas(wave, DK_PAGE_WIDE_CANVAS, range_draw, range_event, 0);
    xfade_stock_tune_bind(wave);
    xfade_stock_sample_bind(
        wave); /* D: the stock SAMP on page 2 too, as on the stock ONESHOT's second SRC page */
    dk_page_bind(wave, play, 1);
    dk_page_bind(wave, xfd, 2);
    dk_page_bind(wave, start, 4);
    dk_page_bind(wave, len, 5);
    dk_page_bind(wave, speed, 6);
    dk_page_bind_local(wave, 0, 7);

    r = dk_sample_pool_open(ctx, &pool);
    if (r != DK_OK)
        return r;
    sample_view_init(&xfade_samples, pool);
    xfade_stock_view_init(pool);
    xfade_playhead_open(ctx); /* optional: without core/dsp-link page 2 draws no playhead */
    xfade_map_open(ctx);      /* optional: the onset maps of the stock samples (src/map.c) */
    return DK_OK;
}

static void fini(dk_module_ctx *ctx)
{
    (void)ctx;
    xfade_map_close();
    xfade_speed_close();
    xfade_playhead_close();
    xfade_stock_view_init(0);
    sample_view_init(&xfade_samples, 0);
}

static void tick(dk_module_ctx *ctx)
{
    (void)ctx;
    xfade_map_tick();
}

const dk_module_def dk_module = {.init = init, .fini = fini, .tick = tick};
