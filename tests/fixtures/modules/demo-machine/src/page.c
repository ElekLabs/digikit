/* The demo machine's parameter table and its pure page draw (src/demo.h). No state, no firmware call: a page is a function of the view. */
#include <dk/ui/ui.h>
#include <dk/page/gen/page_consts.h>
#include "demo.h"

static const demo_option shapes[DEMO_OPTIONS] = {
    {"wave/sine", "SINE"}, {"wave/saw", "SAW"}, {"wave/square", "SQR"}, {"wave/tri", "TRI"}};

/* The order is the order of the words (`demo_params[i]` is word i for the first `demo_word_count()` rows; the local controls, the last rows, have none) and the order of the cells: six to a page, the last page holds the rest. */
const demo_param demo_params[DEMO_PARAMS] = {
    {"Cutoff", "CUT", DEMO_KNOB, 0, 127, 100, "filter/cutoff", 0, DK_ROW_ENCODER},
    {"Decay", "DEC", DEMO_KNOB, 0, 127, 40, "env/decay", 0, DK_ROW_ENCODER},
    {"Pan", "PAN", DEMO_BIPOLAR, 0, 127, 64, "widget/knob-bipolar", 0, DK_ROW_PAN},
    {"Level", "LEV", DEMO_FADER, 0, 127, 100, "widget/fader", 0, DK_ROW_FADER},
    {"Tune", "TUNE", DEMO_TUNE, 4, 124, 64, "widget/tune", 0, DK_ROW_TUNE},
    {"Sample", "SMP", DEMO_SLOT, 0, 15, 3, "play/slot", 0, DK_ROW_SLOT},
    {"Active", "ACT", DEMO_SWITCH, 0, 1, 1, "widget/switch", 0, DK_ROW_ONOFF},
    {"Shape", "SHP", DEMO_CHOICE, 0, DEMO_OPTIONS - 1, 1, 0, shapes, DK_ROW_ENCODER},
    {"Zoom", "ZOOM", DEMO_ZOOM, 0, 36, 4, "play/zoom", 0, DK_ROW_ENCODER},
};

const char *const demo_titles[DEMO_PAGES] = {"VOICE", "LOCAL"};

enum { ZOOM_UNIT = 64, TUNE_EIGHTHS = 8, CENTRE = 64 };

uint32_t demo_word_count(void)
{
    uint32_t n = 0;
    while (n < DEMO_PARAMS && demo_params[n].kind < DEMO_FIRST_LOCAL)
        n++;
    return n;
}

void demo_view_defaults(demo_view *view)
{
    dk_table_defaults(view->value, demo_params, DEMO_PARAMS);
    view->selected = -1;
}

int32_t demo_view_observe(demo_view *view, const dk_page_state *state)
{
    int32_t changed = 0;
    for (uint32_t i = 0; i < demo_word_count() && i < state->word_count; i++) {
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

/* One text writer per kind, picked through a table: a switch would be laid out as a jump table inside the code, which the ISA check of the object refuses. A writer returns the length. */
typedef uint32_t (*text_fn)(char out[DEMO_TEXT], const demo_param *p, int32_t v);

static uint32_t text_number(char out[DEMO_TEXT], const demo_param *p, int32_t v)
{
    (void)p;
    return dk_table_put_number(out, DEMO_TEXT, v);
}

static uint32_t text_bipolar(char out[DEMO_TEXT], const demo_param *p, int32_t v)
{
    (void)p;
    if (v == CENTRE) {
        return dk_table_put_string(out, DEMO_TEXT, "C");
    }
    uint32_t at = dk_table_put_string(out, DEMO_TEXT, v < CENTRE ? "L" : "R");
    return at + dk_table_put_number(out + at, DEMO_TEXT - at, v < CENTRE ? CENTRE - v : v - CENTRE);
}

static uint32_t text_switch(char out[DEMO_TEXT], const demo_param *p, int32_t v)
{
    (void)p;
    return dk_table_put_string(out, DEMO_TEXT, v ? "ON" : "OFF");
}

static uint32_t text_tune(char out[DEMO_TEXT], const demo_param *p, int32_t v)
{
    (void)p;
    uint32_t at = dk_table_put_string(out, DEMO_TEXT, v > CENTRE ? "+" : "");
    return at + dk_table_put_number(out + at, DEMO_TEXT - at, v - CENTRE);
}

static uint32_t text_choice(char out[DEMO_TEXT], const demo_param *p, int32_t v)
{
    return dk_table_put_string(out, DEMO_TEXT, p->options[v].text);
}

static uint32_t text_zoom(char out[DEMO_TEXT], const demo_param *p, int32_t v)
{
    (void)p;
    dk_zoom_text(out, (uint32_t)(256 + v * ZOOM_UNIT));
    return DEMO_TEXT; /* dk_zoom_text ends its text itself */
}

static const text_fn text_of_kind[] = {
    [DEMO_KNOB] = text_number,   [DEMO_BIPOLAR] = text_bipolar, [DEMO_FADER] = text_number,
    [DEMO_SWITCH] = text_switch, [DEMO_TUNE] = text_tune,       [DEMO_SLOT] = text_number,
    [DEMO_CHOICE] = text_choice, [DEMO_ZOOM] = text_zoom,
};

void demo_value_text(char out[DEMO_TEXT], uint32_t index, int32_t value)
{
    const demo_param *p = &demo_params[index];
    int32_t v = dk_table_clamp(value, p);
    uint32_t at = text_of_kind[p->kind](out, p, v);
    if (p->kind != DEMO_ZOOM) {
        out[at] = 0;
    }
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
static dk_table_cell make_cell(uint32_t index, const demo_view *view, char text[DEMO_TEXT],
                               picture_of *pic)
{
    const demo_param *p = &demo_params[index];
    int32_t v = dk_table_clamp(view->value[index], p);
    dk_table_cell out = {0};
    dk_param_cell *cell = &out.cell;
    *cell = (dk_param_cell){
        .label = p->label, .value_text = text, .selected = (int32_t)index == view->selected};
    demo_value_text(text, index, v);
    if (p->kind == DEMO_SLOT || p->kind == DEMO_ZOOM || p->kind == DEMO_CHOICE) {
        pic->param = p;
        pic->value = v;
        if (p->kind == DEMO_CHOICE)
            dk_table_choice_set(&pic->choice, demo_glyph, p, v);
        out.picture = draw_picture;
        out.picture_arg = pic;
    } else {
        cell->glyph = dk_table_glyph(demo_glyph, p->skin);
        cell->value = p->kind == DEMO_TUNE ? (v - CENTRE) * TUNE_EIGHTHS : v;
        cell->min = p->kind == DEMO_TUNE ? -192 : p->min;
        cell->max = p->kind == DEMO_TUNE ? 192 : p->max;
    }
    return out;
}

uint32_t demo_page_cells(uint32_t page)
{
    uint32_t first = page * DEMO_CELLS;
    if (page >= DEMO_PAGES)
        return 0;
    return DEMO_PARAMS - first < DEMO_CELLS ? DEMO_PARAMS - first : DEMO_CELLS;
}

void demo_page_draw(const dk_canvas *canvas, uint32_t page, const demo_view *view)
{
    dk_table_cell cells[DEMO_CELLS];
    char text[DEMO_CELLS][DEMO_TEXT];
    picture_of pics[DEMO_CELLS];
    uint32_t n = demo_page_cells(page);
    for (uint32_t k = 0; k < n; k++)
        cells[k] = make_cell(page * DEMO_CELLS + k, view, text[k], &pics[k]);
    if (n)
        dk_table_page_draw(canvas, cells, n);
}
