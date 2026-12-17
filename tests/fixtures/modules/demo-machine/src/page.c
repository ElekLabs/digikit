/* The demo machine's parameter table and its pure page draw (src/demo.h). No state, no firmware call: a page is a function of the view. */
#include <dk/ui.h>
#include <dk/gen/page_consts.h>
#include "demo.h"

static const demo_option shapes[DEMO_OPTIONS] = {
    {"wave/sine", "SINE"}, {"wave/saw", "SAW"}, {"wave/square", "SQR"}, {"wave/tri", "TRI"}};

/* The order is the order of the words (`demo_params[i]` is word i; the zoom, the last, has none) and the order of the cells: three to a page. */
const demo_param demo_params[DEMO_PARAMS] = {
    {"Cutoff", "CUT", DEMO_KNOB, 0, 127, 100, "filter/cutoff", 0, DK_ROW_ENCODER},
    {"Decay", "DEC", DEMO_KNOB, 0, 127, 40, "env/decay", 0, DK_ROW_ENCODER},
    {"Pan", "PAN", DEMO_BIPOLAR, 0, 127, 64, "widget/knob-bipolar", 0, DK_ROW_PAN},
    {"Level", "LEV", DEMO_FADER, 0, 127, 100, "widget/fader", 0, DK_ROW_FADER},
    {"Active", "ACT", DEMO_SWITCH, 0, 1, 1, "widget/switch", 0, DK_ROW_ONOFF},
    {"Tune", "TUNE", DEMO_TUNE, 4, 124, 64, "widget/tune", 0, DK_ROW_TUNE},
    {"Sample", "SMP", DEMO_SLOT, 0, 15, 3, "play/slot", 0, DK_ROW_SLOT},
    {"Shape", "SHP", DEMO_CHOICE, 0, DEMO_OPTIONS - 1, 1, 0, shapes, DK_ROW_ENCODER},
    {"Zoom", "ZOOM", DEMO_ZOOM, 0, 36, 4, "play/zoom", 0, DK_ROW_ENCODER},
};

const char *const demo_titles[DEMO_PAGES] = {"FILTER", "OUTPUT", "SAMPLE"};

enum { ZOOM_UNIT = 64, TUNE_EIGHTHS = 8, CENTRE = 64 };

void demo_view_defaults(demo_view *view)
{
    dk_table_defaults(view->value, demo_params, DEMO_PARAMS);
    view->selected = -1;
}

int32_t demo_view_observe(demo_view *view, const dk_page_state *state)
{
    int32_t changed = 0;
    for (uint32_t i = 0; i < DEMO_WORDS && i < state->word_count; i++) {
        int32_t raw = state->word_values[i];
        int32_t unit = dk_table_clamp(raw <= 0 ? 0 : raw >> 8, &demo_params[i]);
        if (unit != view->value[i]) {
            view->value[i] = unit;
            view->selected = (int32_t)i;
            changed = 1;
        }
    }
    return changed;
}

void demo_value_text(char out[DEMO_TEXT], uint32_t index, int32_t value)
{
    const demo_param *p = &demo_params[index];
    int32_t v = dk_table_clamp(value, p);
    uint32_t at = 0;
    switch (p->kind) {
    case DEMO_BIPOLAR:
        if (v == CENTRE) {
            at = dk_table_put_string(out, DEMO_TEXT, "C");
        } else {
            at = dk_table_put_string(out, DEMO_TEXT, v < CENTRE ? "L" : "R");
            at +=
                dk_table_put_number(out + at, DEMO_TEXT - at, v < CENTRE ? CENTRE - v : v - CENTRE);
        }
        break;
    case DEMO_SWITCH:
        at = dk_table_put_string(out, DEMO_TEXT, v ? "ON" : "OFF");
        break;
    case DEMO_TUNE:
        at = dk_table_put_string(out, DEMO_TEXT, v > CENTRE ? "+" : "");
        at += dk_table_put_number(out + at, DEMO_TEXT - at, v - CENTRE);
        break;
    case DEMO_CHOICE:
        at = dk_table_put_string(out, DEMO_TEXT, p->options[v].text);
        break;
    case DEMO_ZOOM:
        dk_zoom_text(out, (uint32_t)(256 + v * ZOOM_UNIT));
        return;
    default:
        at = dk_table_put_number(out, DEMO_TEXT, v);
    }
    out[at] = 0;
}

/* what the picture function of a cell needs: the parameter and its value, and for a choice the shared picture's data */
typedef struct picture_of {
    const demo_param *param;
    int32_t value;
    dk_table_choice choice;
} picture_of;

/* the picture of a cell for the kinds that are no value glyph: drawn in the knob box of the cell */
static void draw_picture(const dk_canvas *box, const void *arg)
{
    const picture_of *pic = arg;
    const demo_param *p = pic->param;
    const dk_glyph *icon = dk_table_glyph(demo_glyph, p->skin);
    if (p->kind == DEMO_SLOT)
        dk_slot_draw(box, DK_PLACE_CENTER, icon, (uint32_t)pic->value, DK_SLOT_READY, 0);
    else if (p->kind == DEMO_ZOOM)
        dk_zoom_draw(box, DK_PLACE_CENTER, icon, (uint32_t)(256 + pic->value * ZOOM_UNIT), 0);
    else if (p->kind == DEMO_CHOICE)
        dk_table_choice_picture(box, &pic->choice);
}

/* the cell of parameter `index`; `text` holds its value text and `pic` its picture's data for as long as the cell is used */
static dk_param_cell make_cell(uint32_t index, const demo_view *view, char text[DEMO_TEXT],
                               picture_of *pic)
{
    const demo_param *p = &demo_params[index];
    int32_t v = dk_table_clamp(view->value[index], p);
    dk_param_cell cell = {
        .label = p->label, .value_text = text, .selected = (int32_t)index == view->selected};
    demo_value_text(text, index, v);
    if (p->kind == DEMO_SLOT || p->kind == DEMO_ZOOM || p->kind == DEMO_CHOICE) {
        pic->param = p;
        pic->value = v;
        if (p->kind == DEMO_CHOICE)
            dk_table_choice_set(&pic->choice, demo_glyph, p, v);
        cell.picture = draw_picture;
        cell.picture_arg = pic;
    } else {
        cell.glyph = dk_table_glyph(demo_glyph, p->skin);
        cell.value = p->kind == DEMO_TUNE ? (v - CENTRE) * TUNE_EIGHTHS : v;
        cell.min = p->kind == DEMO_TUNE ? -192 : p->min;
        cell.max = p->kind == DEMO_TUNE ? 192 : p->max;
    }
    return cell;
}

void demo_page_draw(const dk_canvas *canvas, uint32_t page, const demo_view *view)
{
    dk_param_cell cells[DEMO_CELLS];
    char text[DEMO_CELLS][DEMO_TEXT];
    picture_of pics[DEMO_CELLS];
    if (page >= DEMO_PAGES)
        return;
    for (uint32_t k = 0; k < DEMO_CELLS; k++)
        cells[k] = make_cell(page * DEMO_CELLS + k, view, text[k], &pics[k]);
    dk_param_page_draw(canvas, cells, DEMO_CELLS, 0, 0, 0);
}
