/* The demo effect's parameter table and its pure page draw (src/fxdemo.h). No state, no firmware call: a page is a function of the view. */
#include <dk/ui/ui.h>
#include "fxdemo.h"

static const fxdemo_option fxdemo_modes[FXDEMO_OPTIONS] = {
    {"wave/sine", "SINE"}, {"wave/tri", "TRI"}, {"wave/saw", "SAW"}, {"wave/square", "SQR"}};

/* The order is the order of the cells: four, the cells of the stock FX page. The mix is the effect's MIX knob; the others are the knobs of its page, in order (the words p0 to p2). */
const fxdemo_param fxdemo_params[FXDEMO_PARAMS] = {
    {"Mix", "MIX", FXDEMO_MIX, 0, 127, 127, "fx/mix", 0, DK_TABLE_NO_ROW},
    {"Time", "TIME", FXDEMO_KNOB, 0, 127, 64, "fx/delay", 0, DK_TABLE_NO_ROW},
    {"Feedback", "FDBK", FXDEMO_KNOB, 0, 127, 40, "fx/feedback", 0, DK_TABLE_NO_ROW},
    {"Mode", "MODE", FXDEMO_CHOICE, 0, FXDEMO_OPTIONS - 1, 0, 0, fxdemo_modes, DK_TABLE_NO_ROW},
};

void fxdemo_view_defaults(fxdemo_view *view)
{
    dk_table_defaults(view->value, fxdemo_params, FXDEMO_PARAMS);
    view->selected = -1;
    view->allowed = DK_ROUTE_MASTER | DK_ROUTE_SEND;
    view->active = DK_ROUTE_MASTER;
}

void fxdemo_value_text(char out[FXDEMO_TEXT], uint32_t index, int32_t value)
{
    const fxdemo_param *p = &fxdemo_params[index];
    int32_t v = dk_table_clamp(value, p);
    uint32_t at = p->kind == FXDEMO_CHOICE
                      ? dk_table_put_string(out, FXDEMO_TEXT, p->options[v].text)
                      : dk_table_put_number(out, FXDEMO_TEXT, v);
    out[at] = 0;
}

/* The parameter page: the stock grid of 4 x 2, the parameters in its first cells and the placeholders in the rest. */
static void fxdemo_draw_params(const dk_canvas *canvas, const fxdemo_view *view)
{
    char text[FXDEMO_PARAMS][FXDEMO_TEXT];
    dk_table_choice choice[FXDEMO_PARAMS];
    dk_table_cell cells[FXDEMO_PARAMS];
    for (uint32_t i = 0; i < FXDEMO_PARAMS; i++) {
        const fxdemo_param *p = &fxdemo_params[i];
        int32_t v = dk_table_clamp(view->value[i], p);
        fxdemo_value_text(text[i], i, v);
        cells[i].picture = 0;
        cells[i].picture_arg = 0;
        cells[i].cell = (dk_param_cell){.label = p->label,
                                        .value_text = text[i],
                                        .value = v,
                                        .min = p->min,
                                        .max = p->max,
                                        .selected = (int32_t)i == view->selected};
        if (p->kind == FXDEMO_CHOICE) {
            dk_table_choice_set(&choice[i], fxdemo_glyph, p, v);
            cells[i].picture = dk_table_choice_picture;
            cells[i].picture_arg = &choice[i];
        } else {
            cells[i].cell.glyph = dk_table_glyph(fxdemo_glyph, p->skin);
        }
    }
    dk_table_page_draw(canvas, cells, FXDEMO_PARAMS);
}

void fxdemo_page_draw(const dk_canvas *canvas, uint32_t page, const fxdemo_view *view)
{
    if (page == 0)
        fxdemo_draw_params(canvas, view);
    else if (page == 1)
        dk_route_draw(canvas, view->allowed, view->active, 0);
}
