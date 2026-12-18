/* test/demo-fx: an effect declared from the parameter table of src/fxdemo.h (one table, read here to register and in src/page.c to draw the host stories' design). On the device the effect
   is on the stock FX page: the MIX knob is the framework's (its default from the table), the other rows of the table are the knobs of the effect's page, in order. The effect starts as an
   insert on the master and can be switched to a send (DK_ROUTE_MASTER | DK_ROUTE_SEND). Until fx step F6 adds an FX canvas hook the page is not drawn by the module. */
#include <stdint.h>
#include <dk/core/module.h>
#include <dk/page/gen/page_consts.h>
#include <dk_glyphs.h>
#include "fxdemo.h"
#include "module_ids.h"

/* The glyphs the table names: a module links the glyphs its sources spell, so this list holds the glyphs of the ids of src/page.c; `init` checks that it covers every id of the table. */
const dk_glyph *fxdemo_glyph(const char *id)
{
    static const struct {
        const char *id;
        const dk_glyph *glyph;
    } glyphs[] = {
        {"fx/delay", &dk_glyph_fx_delay},   {"fx/feedback", &dk_glyph_fx_feedback},
        {"fx/mix", &dk_glyph_fx_mix},       {"wave/saw", &dk_glyph_wave_saw},
        {"wave/sine", &dk_glyph_wave_sine}, {"wave/square", &dk_glyph_wave_square},
        {"wave/tri", &dk_glyph_wave_tri},
    };
    for (uint32_t i = 0; id && i < sizeof glyphs / sizeof glyphs[0]; i++) {
        const char *a = glyphs[i].id;
        const char *b = id;
        while (*a && *a == *b) {
            a++;
            b++;
        }
        if (*a == *b)
            return glyphs[i].glyph;
    }
    return 0;
}

static int32_t init(dk_module_ctx *ctx)
{
    dk_fx *fx;
    dk_page *page;
    if (dk_table_glyphs_known(fxdemo_glyph, fxdemo_params, FXDEMO_PARAMS) != 0)
        return DK_E_FORMAT;
    fx = dk_fx_add(ctx, DK_FX_ID_ECHO, "Demo Echo", "ECH");
    page = dk_fx_add_page(fx, "Demo Echo", "ECH");
    dk_fx_set_routes(fx, DK_ROUTE_MASTER | DK_ROUTE_SEND, DK_ROUTE_MASTER);
    for (uint32_t i = 0; i < FXDEMO_PARAMS; i++) {
        const fxdemo_param *p = &fxdemo_params[i];
        const dk_glyph *glyph = dk_table_glyph(fxdemo_glyph, p->skin);
        dk_param *param;
        if (p->kind == FXDEMO_MIX) {
            dk_fx_set_mix(fx, (uint32_t)p->def);
            continue;
        }
        param = dk_fx_page_add_param(page, p->name, p->label, DK_PERCENT, (float)p->min,
                                     (float)p->max, (float)p->def);
        if (glyph)
            dk_fx_param_set_glyph(param, glyph);
    }
    return DK_OK;
}

const dk_module_def dk_module = {.init = init};
