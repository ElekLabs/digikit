/* The machine of alexdorfler/freesample: a groovebox sampler voice. It plays an entry of the module's sample pool with a start point, four play
   modes, a tune and GRIT, the colour of an early sampler. The sample pool, the SMP click list and the pool-safe reader follow digikit/shot.
   The parameter words are those of src/freesample.h; the DSP is src/dsp/freesample.s. */
#include <dk/core/module.h>
#include <dk/gen/machine.h>
#include <dk/gen/page_consts.h>
#include <dk/platform/param.h>
#include <dk/platform/ui.h>
#include <dk/sample/picker.h>
#include <dk/sample/pool.h>
#include <dk_glyphs.h>
#include "freesample.h"
#include "module_ids.h"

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
    dk_param *tune = dk_machine_page_add_param(p, "Pitch", "TUNE", FSMP_D_TUNE);
    dk_machine_param_set_glyph(tune, &dk_glyph_widget_tune);
    dk_param *start = dk_machine_page_add_param(p, "Start", "STRT", FSMP_D_START);
    dk_machine_param_set_glyph(start, &dk_glyph_play_start_knob);
    dk_param *play = dk_machine_page_add_param(p, "Play", "PLAY", FSMP_D_PLAY);
    dk_machine_param_set_glyph(play, &dk_glyph_play_mode);
    dk_machine_param_set_range(play, 0, 3);
    dk_machine_param_set_row(play, DK_ROW_PLAY);
    dk_machine_page_add_param(p, "Grit", "GRIT", FSMP_D_GRIT);

    r = dk_sample_pool_open(ctx, &pool);
    if (r != DK_OK)
        return r;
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
