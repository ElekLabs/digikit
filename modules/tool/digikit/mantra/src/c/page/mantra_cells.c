/* mantra_cells: see mantra_cells.h. */
#include "mantra_cells.h"

#include <dk/core/text.h>
#include <dk/page/gen/page_consts.h>

/* The widest stock stepped parameter has 63 units (finding 201 section 5c).
 * A wider range turns like a stock 0 to 127 parameter. */
#define STEPPED_WIDTH_MAX 63
/* The words in one unit of a stock role. */
#define WORD 256
/* A missing generator is in the middle, so a turn either way selects the first one. */
enum { MISSING_VALUE = 1, MISSING_MAX = 2 };

static int32_t clamp(int32_t v, int32_t lo, int32_t hi)
{
    return v < lo ? lo : (v > hi ? hi : v);
}

/* 0 when the cell is not a param cell. */
static const script_vm_param *param_of(const track_input *in, uint32_t index)
{
    const mantra_script *g = in->setting->generator;
    if (!g || index < TRACK_CELL_PARAM || index - TRACK_CELL_PARAM >= g->declared.param_count)
        return 0;
    return &g->declared.params[index - TRACK_CELL_PARAM];
}

static int32_t param_max(const script_vm_param *p, const track_input *in)
{
    const int32_t max = mantra_script_param_max(p);
    if (p->max == SCRIPT_VM_LENGTH_BOUND && in->length && (int32_t)in->length < max)
        return (int32_t)in->length;
    return max;
}

/* Uses the declared range, so the knob feel does not change with the track's length. */
static int is_large(const script_vm_param *p)
{
    return !p->choice_count && mantra_script_param_max(p) - p->min > STEPPED_WIDTH_MAX;
}

static int32_t param_value(const script_vm_param *p, const track_input *in, uint32_t index)
{
    return clamp(in->setting->values[index - TRACK_CELL_PARAM], p->min, param_max(p, in));
}

static uint32_t generator_index(const track_input *in)
{
    for (uint32_t i = 0; i < in->generator_count; ++i)
        if (in->generator_at(i) == in->setting->generator)
            return i;
    return 0;
}

static int32_t last_generator(const track_input *in)
{
    return in->generator_count ? (int32_t)in->generator_count - 1 : 0;
}

uint32_t track_cells_count(const track_input *in)
{
    if (track_input_state(in) == PAGE_NO_TRACK)
        return 0;
    const mantra_script *g = in->setting->generator;
    return TRACK_CELL_PARAM + (g ? g->declared.param_count : 0u);
}

static dk_cell number(int32_t min, int32_t max, int32_t value, uint32_t feel)
{
    return (dk_cell){.min = min, .max = max, .value = value, .feel = feel};
}

void track_cells_fill(const track_input *in, uint32_t index, dk_cell *out)
{
    const script_vm_param *p = param_of(in, index);
    if (index == TRACK_CELL_ON)
        *out = number(0, 1, in->setting->on ? 1 : 0, DK_FEEL_STEPPED);
    else if (index == TRACK_CELL_GENERATOR && !in->setting->generator)
        *out = number(0, MISSING_MAX, MISSING_VALUE, DK_FEEL_STEPPED);
    else if (index == TRACK_CELL_GENERATOR)
        *out = number(0, last_generator(in), (int32_t)generator_index(in), DK_FEEL_STEPPED);
    else if (!p)
        *out = number(0, 0, 0, DK_FEEL_STEPPED);
    else if (is_large(p))
        *out = number(p->min * WORD, param_max(p, in) * WORD, param_value(p, in, index) * WORD,
                      DK_ROW_ENCODER);
    else
        *out = number(p->min, param_max(p, in), param_value(p, in, index), DK_FEEL_STEPPED);
}

static void face_of(track_cell_face *out, const char *label, int32_t value, int32_t min,
                    int32_t max)
{
    dk_text_copy(out->label, TRACK_CELL_TEXT_MAX, label);
    out->value = value;
    out->min = min;
    out->max = max;
}

void track_cells_face(const track_input *in, uint32_t index, track_cell_face *out)
{
    *out = (track_cell_face){0};
    if (index == TRACK_CELL_ON) {
        face_of(out, "On", in->setting->on ? 1 : 0, 0, 1);
        out->toggle = 1;
        dk_text_copy(out->text, TRACK_CELL_TEXT_MAX, out->value ? "ON" : "OFF");
        return;
    }
    if (index == TRACK_CELL_GENERATOR) {
        const mantra_script *g = in->setting->generator;
        face_of(out, "Gen", g ? (int32_t)generator_index(in) : 0, 0, last_generator(in));
        if (g)
            mantra_script_label(g->name, out->text, TRACK_CELL_TEXT_MAX);
        else
            dk_text_copy(out->text, TRACK_CELL_TEXT_MAX, "?");
        return;
    }
    const script_vm_param *p = param_of(in, index);
    if (!p)
        return;
    char label[TRACK_CELL_TEXT_MAX];
    mantra_script_label(p->name, label, sizeof label);
    face_of(out, label, param_value(p, in, index), p->min, param_max(p, in));
    if ((uint32_t)out->value < p->choice_count)
        dk_text_copy(out->text, TRACK_CELL_TEXT_MAX,
                     mantra_script_param_choice(p, (uint32_t)out->value));
    else {
        char number_text[12];
        dk_text_itoa(number_text, out->value);
        dk_text_copy(out->text, TRACK_CELL_TEXT_MAX, number_text);
    }
}

static int edit_on(page_edit *out, const track_input *in, int32_t value, uint32_t func)
{
    const uint32_t on = value > 0 ? 1u : 0u;
    if (on == (in->setting->on ? 1u : 0u))
        return 0;
    out->on = on;
    out->freeze = func && !on && track_input_state(in) == PAGE_EDIT;
    return 1;
}

static int edit_generator(page_edit *out, const track_input *in, int32_t value)
{
    const int gone = !in->setting->generator;
    if (!in->generator_count || value == (gone ? MISSING_VALUE : (int32_t)generator_index(in)))
        return 0;
    out->generator = in->generator_at((uint32_t)(gone ? 0 : clamp(value, 0, last_generator(in))));
    return 1;
}

int track_cells_edit(page_edit *out, const track_input *in, uint32_t index, int32_t value,
                     uint32_t func)
{
    if (index >= track_cells_count(in))
        return 0;
    *out = (page_edit){.on = in->setting->on ? 1u : 0u, .generator = in->setting->generator};
    if (index == TRACK_CELL_ON)
        return edit_on(out, in, value, func);
    if (index == TRACK_CELL_GENERATOR)
        return edit_generator(out, in, value);
    const script_vm_param *p = param_of(in, index);
    if (!p)
        return 0;
    const int32_t to = clamp(is_large(p) ? value / WORD : value, p->min, param_max(p, in));
    if (to == param_value(p, in, index))
        return 0;
    out->has_value = 1;
    out->param = index - TRACK_CELL_PARAM;
    out->value = to;
    return 1;
}
