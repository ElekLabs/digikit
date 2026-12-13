/* The machine of alexdorfler/freesample: the sample part of a classic groovebox, in its ranges. It plays the sample its track's own sample slot
   selects (knob D of the stock SRC page, from the project's pool) with PITCH (the original's table), START POINT, REVERSE and GLIDE on knobs
   B C E F; A stays the stock TUNE and H the stock LEV (the part's LEVEL). A second page follows the knob page: the track's sample slot, PITCH,
   and the START POINT on a bar, with STRT, REV and GLID along the bottom.
   The parameter words are those of src/freesample.h; the DSP is src/dsp/freesample.s. */
#include <dk/core/module.h>
#include <dk/gen/imports/runtime.h>
#include <dk/gen/machine.h>
#include <dk/gen/page_consts.h>
#include <dk/platform/param.h>
#include <dk/page/page.h>
#include <dk_glyphs.h>
#include "freesample.h"
#include "module_ids.h"

#define FSMP_WORD_SAMPLE_SLOT 28u /* the Sound word of the stock sample slot (devices/digitakt-ii.toml [parameter_watches] sampleSlot) */

static unsigned unit(int32_t raw)
{
    unsigned v = raw <= 0 ? 0 : (unsigned)raw >> 8;
    return v > 127 ? 127 : v;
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

/* A stock slot id (bank << 7 | index, 127 slots a bank, finding 109) as the stock SRC page shows it: bank A three digits ("001"), from bank
   B on the bank letter first ("B001"); "--" for none. */
static void slot_text(const dk_page_canvas_v1 *c, int x, int y, int32_t slot)
{
    char text[5] = "--";
    unsigned id = slot < 0 ? 0u : (unsigned)slot & 0x3ffu, index = id & 0x7fu, at = 0;
    if (index != 0) {
        if (id >> 7)
            text[at++] = (char)('A' + (id >> 7));
        text[at++] = (char)('0' + index / 100);
        text[at++] = (char)('0' + index / 10 % 10);
        text[at++] = (char)('0' + index % 10);
        text[at] = 0;
    }
    c->text(x, y, text);
}

/* Page 2: the track's sample slot (knob D of the SRC page, read from the live kit; "--" before a kit is loaded), PITCH as the original shows
   it (-63 .. +63), the START POINT as a mark on a bar over the whole sample (REVERSE plays from the end down to it), and STRT, REV, GLID. */
static void sample_draw(void *arg, const dk_page_frame *f)
{
    const dk_page_canvas_v1 *c = &f->canvas;
    int32_t slot = -1;
    unsigned start;
    (void)arg;
    if (f->version != 1 || f->size < sizeof(*f) || f->track >= 16 || f->word_count < FSMP_P_COUNT)
        return;
    if (dk_debug_read_parameter(1, f->track, FSMP_WORD_SAMPLE_SLOT, &slot) != 0)
        slot = -1;
    c->text(2, 6, "SLOT");
    slot_text(c, 4, 14, slot);
    c->text(52, 6, "PTCH");
    number(c, 54, 14, (int)unit(f->word_values[FSMP_P_PITCH]) - 64);
    start = unit(f->word_values[FSMP_P_START]);
    c->fill_rect(2, 28, 96, 29, 1); /* the bar's outline: top, bottom and both ends */
    c->fill_rect(2, 36, 96, 37, 1);
    c->fill_rect(2, 28, 3, 37, 1);
    c->fill_rect(95, 28, 96, 37, 1);
    c->fill_rect(3 + (int32_t)(start * 91u / 127u), 29, 5 + (int32_t)(start * 91u / 127u), 36, 1); /* the START mark */
    c->text(5, 52, "STRT");
    number(c, 8, 46, (int)start);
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

static int32_t init(dk_module_ctx *ctx)
{
    dk_machine *m = dk_machine_add(ctx, DK_MACHINE_ID_FREESAMPLE, "Freesample", "FSMP");
    dk_page *p = dk_machine_add_page(m, "Freesample", "FSMP");
    dk_param *pitch = dk_machine_page_add_param(p, "Pitch", "PTCH", FSMP_D_PITCH);
    dk_machine_param_set_range(pitch, 1, 127);
    dk_param *start = dk_machine_page_add_param(p, "Start", "STRT", FSMP_D_START);
    dk_machine_param_set_glyph(start, &dk_glyph_play_start_knob);
    dk_param *rev = dk_machine_page_add_param(p, "Reverse", "REV", FSMP_D_REV);
    dk_machine_param_set_range(rev, 0, 1);
    dk_machine_param_set_row(rev, DK_ROW_ONOFF);
    dk_param *glide = dk_machine_page_add_param(p, "Glide", "GLID", FSMP_D_GLIDE);

    /* Page 2, after the knob page: PITCH C, STRT E, REV F, GLID G; the slot is the stock knob D of page 1. */
    dk_page *view = dk_machine_add_page(m, "Freesample WAVE", "FSMP");
    dk_machine_page_set_canvas(view, 0, sample_draw, no_event, 0);
    dk_machine_page_bind(view, pitch, 2);
    dk_machine_page_bind(view, start, 4);
    dk_machine_page_bind(view, rev, 5);
    dk_machine_page_bind(view, glide, 6);
    return DK_OK;
}

const dk_module_def dk_module = {.init = init};
