/* The machine of alexdorfler/freesynth, declared by builder calls in init: one machine `freesynth` with six parameters on its knob page,
   in the order of FS_P_* (src/freesynth.h): TYPE, WAVE, EDIT1, EDIT2, GLIDE, LEVEL on knobs B C E F G H; knob A stays TUNE.
   The track's own FLTR, AMP and LFO pages shape the voice after the oscillator, as on a sample. The DSP is src/dsp/freesynth.s.
   PCM+COMB and PCM+WS play an entry of the module's sample pool (16 entries, <dk/sample/pool.h>): WAVE 0 .. 15 picks it. A click on WAVE
   opens the pool list, as the sample slot does: YES on an entry opens the file browser, YES on a file loads it, sets WAVE to the entry
   and returns to the page. */
#include <dk/core/module.h>
#include <dk/gen/page_consts.h>
#include <dk/gen/machine.h>
#include <dk/platform/param.h>
#include <dk/platform/ui.h>
#include <dk/sample/pool.h>
#include <dk/sample/picker.h>
#include "freesynth.h"
#include "module_ids.h"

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

    dk_param *type = dk_machine_page_add_param(p, "Type", "TYPE", FS_D_TYPE);
    dk_machine_param_set_range(type, 0, FS_TYPES - 1);
    dk_param *wave = dk_machine_page_add_param(p, "Wave", "WAVE", FS_D_WAVE);
    dk_machine_param_set_range(wave, 0, FS_WAVES - 1);
    dk_machine_param_on_click(wave, wave_click, 0);
    dk_machine_page_add_param(p, "Edit 1", "ED1", FS_D_EDIT1);
    dk_machine_page_add_param(p, "Edit 2", "ED2", FS_D_EDIT2);
    dk_machine_page_add_param(p, "Glide", "GLID", FS_D_GLIDE);
    dk_machine_page_add_param(p, "Level", "LEV", FS_D_LEVEL);

    r = dk_sample_pool_open(ctx, &pool);
    if (r != DK_OK)
        return r;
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
}

const dk_module_def dk_module = {.init = init, .fini = fini};
