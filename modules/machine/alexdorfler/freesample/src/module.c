/* The machine of alexdorfler/freesample: the sample part of a classic groovebox, in its ranges. It plays an entry of the module's sample pool
   with PITCH (the original's table), START POINT, REVERSE and GLIDE on knobs B C E F G; A stays the stock TUNE and H the stock LEV (the part's
   LEVEL). A second page follows the knob page: the pool entry as the sample slot shows it and its waveform with the START POINT mark.
   The sample pool, the SMP click list and the pool-safe reader follow digikit/shot.
   The parameter words are those of src/freesample.h; the DSP is src/dsp/freesample.s. */
#include <dk/core/module.h>
#include <dk/gen/machine.h>
#include <dk/gen/page_consts.h>
#include <dk/platform/param.h>
#include <dk/platform/ui.h>
#include <dk/sample/picker.h>
#include <dk/sample/pool.h>
#include <dk/page/page.h>
#include <dk/page/widgets.h>
#include <dk/sample/view.h>
#include <dk_glyphs.h>
#include "freesample.h"
#include "module_ids.h"

static dk_sample_pool *g_pool;
static dk_sample_peak peaks[DK_SAMPLE_PEAK_BINS]; /* the overview of the shown entry (page 2) */
static int32_t peak_count;
static uint32_t peak_slot = DK_SAMPLE_POOL_ENTRIES, peak_token, peak_failed[DK_SAMPLE_POOL_ENTRIES];

static unsigned unit(int32_t raw)
{
    unsigned v = raw <= 0 ? 0 : (unsigned)raw >> 8;
    return v > 127 ? 127 : v;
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

/* Page 2: SMP at B as the sample slot shows it (dotted: empty), PITCH at C as the original shows it (-63 .. +63), the waveform of the entry
   with the START POINT mark (REVERSE plays from the end down to it), and STRT, REV, GLID along the bottom. */
static void sample_draw(void *arg, const dk_page_frame *f)
{
    const dk_page_canvas_v1 *c = &f->canvas;
    dk_sample_info info;
    dk_sample_view_rect plot = {0, 22, 98, 40};
    uint32_t frames = 127, start;
    unsigned bins = 0;
    (void)arg;
    if (f->version != 1 || f->size < sizeof(*f) || f->track >= 16 || f->word_count < FSMP_P_COUNT)
        return;
    unsigned slot = unit(f->word_values[FSMP_P_SMP]);
    if (slot > DK_SAMPLE_POOL_ENTRIES - 1)
        slot = DK_SAMPLE_POOL_ENTRIES - 1;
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
    start = dk_sample_view_fraction(frames, unit(f->word_values[FSMP_P_START]) << 8, 32512);
    if (start > frames)
        start = frames;
    dk_page_sample(c, 24, 0, slot, state);
    c->text(52, 6, "PTCH");
    number(c, 54, 14, (int)unit(f->word_values[FSMP_P_PITCH]) - 64);
    dk_sample_view_draw(c, plot, frames, 0, frames, bins ? peaks : 0, bins, 0, 0, start, frames);
    c->text(5, 52, "STRT");
    number(c, 8, 46, (int)unit(f->word_values[FSMP_P_START]));
    c->text(30, 52, "REV");
    c->text(31, 46, unit(f->word_values[FSMP_P_REV]) ? "ON" : "OFF");
    c->text(55, 52, "GLID");
    number(c, 58, 46, (int)unit(f->word_values[FSMP_P_GLIDE]));
}

static void no_event(void *arg, const dk_page_event *event)
{
    (void)arg;
    (void)event;
}

static dk_ui *g_ui;
static uint32_t click_track; /* the track of the page the SMP click came from: where the pick sets SMP */

static void smp_click(void *arg, uint32_t track);

static int32_t init(dk_module_ctx *ctx)
{
    dk_sample_pool *pool;
    dk_files *files;
    dk_settings *settings;
    int32_t r;

    dk_machine *m = dk_machine_add(ctx, DK_MACHINE_ID_FREESAMPLE, "Freesample", "FSMP");
    dk_page *p = dk_machine_add_page(m, "Freesample", "FSMP");
    dk_param *smp = dk_machine_page_add_param(p, "Sample", "SMP", FSMP_D_SMP);
    dk_machine_param_set_range(smp, 0, 15);
    dk_machine_param_set_latched(smp);
    dk_machine_param_on_click(smp, smp_click, 0);
    dk_param *pitch = dk_machine_page_add_param(p, "Pitch", "PTCH", FSMP_D_PITCH);
    dk_machine_param_set_range(pitch, 1, 127);
    dk_param *start = dk_machine_page_add_param(p, "Start", "STRT", FSMP_D_START);
    dk_machine_param_set_glyph(start, &dk_glyph_play_start_knob);
    dk_param *rev = dk_machine_page_add_param(p, "Reverse", "REV", FSMP_D_REV);
    dk_machine_param_set_range(rev, 0, 1);
    dk_machine_param_set_row(rev, DK_ROW_ONOFF);
    dk_param *glide = dk_machine_page_add_param(p, "Glide", "GLID", FSMP_D_GLIDE);

    /* Page 2, after the knob page: SMP B as the sample slot, the waveform with the START POINT mark, PITCH C, STRT E, REV F, GLID G. */
    dk_page *view = dk_machine_add_page(m, "Freesample WAVE", "FSMP");
    dk_machine_page_set_canvas(view, 0, sample_draw, no_event, 0);
    dk_machine_page_bind(view, smp, 1);
    dk_machine_page_bind(view, pitch, 2);
    dk_machine_page_bind(view, start, 4);
    dk_machine_page_bind(view, rev, 5);
    dk_machine_page_bind(view, glide, 6);

    r = dk_sample_pool_open(ctx, &pool);
    if (r != DK_OK)
        return r;
    g_pool = pool;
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
    g_pool = 0;
    peak_slot = DK_SAMPLE_POOL_ENTRIES;
}

const dk_module_def dk_module = {.init = init, .fini = fini};

/* The pick: SMP of the clicked track becomes the pool index (raw = unit * 256). A refusal shows as a toast. */
static void smp_pick(void *arg, int32_t index)
{
    int32_t rc;
    (void)arg;
    rc = dk_machine_param_set(click_track, FSMP_P_SMP, index << 8);
    if (rc == DK_PARAM_E_HELD)
        dk_ui_toast(g_ui, "RELEASE TRIG TO SET SMP");
    else if (rc < 0)
        dk_ui_toast(g_ui, "SMP NOT SET");
}

/* A click on SMP opens the pool's slot list with the current entry marked; YES on a slot opens the file browser for it, YES on a file loads it
   into that slot and sets SMP to it. */
static void smp_click(void *arg, uint32_t track)
{
    int32_t raw;
    (void)arg;
    click_track = track;
    raw = dk_machine_param_get(track, FSMP_P_SMP);
    dk_sample_picker_open_pool(DK_PARAM_IS_ERROR(raw) || raw < 0 ? -1 : (int32_t)(raw >> 8), smp_pick, 0);
}
