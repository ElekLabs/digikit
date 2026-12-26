/* test/glyph-params: a machine with two params. LEVEL draws the default set's filter/cutoff glyph in its cell in place of the stock knob; PLAIN keeps the stock knob. The voices do
   nothing (the SHARC symbols are _gmach_render, _gmach_note_on and _gmach_desc; the peer voice's are the same without the underscore). */
#include <dk/core/module.h>
#include <dk/page/gen/page_consts.h>
#include <dk_glyphs.h>
#include "module_ids.h"

static int32_t init(dk_module_ctx *ctx)
{
    dk_machine *m = dk_machine_add(ctx, DK_MACHINE_ID_GMACH, "Glyphs", "GLY");
    dk_page *p = dk_machine_add_page(m, "Glyphs", "GLY");
    dk_param *level = dk_machine_page_add_param(p, "Level", "LEVEL", 0);
    dk_machine_param_set_glyph(level, &dk_glyph_filter_cutoff);
    dk_machine_page_add_param(p, "Plain", "PLAIN", 64);
    return DK_OK;
}

const dk_module_def dk_module = {.init = init};
