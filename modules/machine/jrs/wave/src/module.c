/* The machine of jrs/wave, declared by builder calls in init: one mono machine `wave`, a wavetable oscillator that reads two tables of
   its sample pool, with six parameters shown through a knob page and two canvas pages. The DSP symbols are in src/dsp/wave.s; the
   parameter words and the table format (src/wave_params.h) are shared with it. src/pages.c draws the canvas pages; src/table_view.c
   reads the frames they show; src/tbl_list.c is the TBL list; src/wave_job.c builds tables (GEN, CONVERT) with src/wt.c, src/wt_gen.c
   and src/wt_conv.c. The pool (16 entries, eight pairs of table A and table B) is the runtime's per-module table
   (<dk/sample/pool.h>); files are loaded into it by the picker (FUNC + YES in the TBL list) and by the table tools. */
#include <dk/sample/picker.h>
#include "wave.h"
#include "module_ids.h"
#include "table_view.h"
#include "tbl_list.h"
#include "wave_env.h"
#include "wave_job.h"

wave_env wave;

/* Click on TBL at D (release without a turn): the runtime's page hook calls this in the UI task with the track of the page. The TBL list
   (src/tbl_list.c) opens over the page in the click flow, so its YES can set TBL. */
static void tbl_click(void *arg, uint32_t track)
{
    (void)arg;
    tbl_list_open(track);
}

static int32_t init(dk_module_ctx *ctx)
{
    int32_t r;

    dk_machine *m = dk_module_ctx_add_machine(ctx, DK_MACHINE_ID_WAVE, "WAVE", "WAVE");
    /* The SRC page: A TUNE, B POS A, C POS B, D TBL, E BLND, F WARP, G DET, H LEV.
       TUNE is the stock tune of knob A, folded into the voice's pitch by the adapter (the DSP reads only the pitch). The canvas pages
       show it at rest: the upstream SDK cannot bind A to the stock TUNE (README.md "TUNE").
       POS A, POS B: 0 .. 127 over the frames of table A and table B. BLND: 0 is reader A, 127 reader B.
       WARP, DET: 64 is 0, shown -64 .. +63. WARP bends the phase of both readers; DET detunes reader B, an octave at both ends.
       TBL: the table pair, 0 .. 7, shown as 1 .. 8 (p-lockable, latched at the note; a click opens the TBL list).
       LEV: the track level (drawn like stock; the word on knob 7 fixes the track's level).
       The words are in the order of WAVE_P_*: POS A, POS B, BLND, WARP, DET, TBL. */
    dk_page *knobs = dk_machine_add_page(m, "WAVE", "WAVE");
    dk_param *pos_a = dk_page_add_param(knobs, "Position A", "POSA", 0);
    dk_param *pos_b = dk_page_add_param(knobs, "Position B", "POSB", 0);
    dk_param *blend = dk_page_add_param(knobs, "Blend", "BLND", 0);
    dk_param *warp = dk_page_add_param(knobs, "Warp", "WARP", WAVE_BIPOLAR_ZERO);
    dk_param *detune = dk_page_add_param(knobs, "Detune", "DET", WAVE_BIPOLAR_ZERO);
    dk_param *table = dk_page_add_param(knobs, "Table", "TBL", 0);
    dk_param_range(table, 0, WAVE_PAIRS - 1);
    dk_param_latched(table);
    dk_param_on_click(table, tbl_click, 0);

    dk_page *controls = dk_machine_add_page(m, "WAVE", "WAVE");
    dk_page_canvas(controls, DK_PAGE_STOCK_OVERLAY, wave_controls_draw, wave_table_event, 0);
    dk_page_bind(controls, pos_a, 1);
    dk_page_bind(controls, pos_b, 2);
    dk_page_bind(controls, table, 3);
    dk_page_bind(controls, blend, 4);
    dk_page_bind(controls, warp, 5);
    dk_page_bind(controls, detune, 6);

    /* Page 2, two views that H switches (src/wave_env.c): the tables (A the seed, F the conversion mode, G the frame count) and the
       machine's own envelope (A ATK, B DEC, C SUS, E REL, F AMT, G DEST). D is TBL; the other seven are page-local, numbered in knob
       order. The Digitakt II takes two canvas pages for a machine, so the envelope has no page of its own. */
    dk_page *tables = dk_machine_add_page(m, "WAVE TABLE", "WAVE");
    dk_page_canvas(tables, DK_PAGE_WIDE_CANVAS, wave_env_page_draw, wave_env_page_event, 0);
    dk_page_bind(tables, table, 3);
    for (uint32_t i = 0; i < 7; i++)
        dk_page_bind_local(tables, i, i < 3 ? i : i + 1);

    r = dk_sample_pool_open(ctx, &wave.pool);
    if (r != DK_OK)
        return r;
    table_view_init(wave.pool);
    /* the picker, the list and the tools are optional: when they cannot start, a click on TBL does nothing. Without settings the picker
       does not keep the pool list and the tools start from their defaults. */
    if (dk_settings_open(ctx, &wave.settings) != DK_OK)
        wave.settings = 0;
    wave_tools_load();
    if (dk_dsp_link_open(ctx, &wave.link) != DK_OK)
        wave.link = 0;
    wave_env_load();
    if (dk_files_open(ctx, &wave.files) == DK_OK && dk_ui_open(ctx, &wave.ui) == DK_OK)
        dk_sample_picker_init(wave.pool, wave.files, wave.ui, wave.settings);
    else
        wave.ui = 0;
    return DK_OK;
}

static void fini(dk_module_ctx *ctx)
{
    (void)ctx;
    wave_job_fini();
    tbl_list_fini();
    dk_sample_picker_fini();
    table_view_init(0);
}

const dk_module_def dk_module = {.init = init, .fini = fini};
