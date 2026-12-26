/* mantra_cells: see mantra_cells.h. */
#include "mantra_cells.h"

#include <dk/core/text.h>
#include <dk/page/gen/page_consts.h>

#include "page_title.h"

/* The widest stock parameter of the stepped class is 63 units (finding 201 section 5c): a number with a wider declared range is turned as a stock 0 to 127 parameter is. */
#define STEPPED_WIDTH_MAX 63
/* The words of a unit of a stock role. */
#define WORD 256
/* The cell of a generator this build lacks: a middle value, so that a step either way is a change, which picks the first generator. */
enum { GONE_AT = 1, GONE_MAX = 2 };

static int32_t held(int32_t v, int32_t lo, int32_t hi)
{
    return v < lo ? lo : (v > hi ? hi : v);
}

/* The parameter of cell `index`: 0 when the cell is none of the parameters'. */
static const dk_generator_param *param_of(const track_input *in, uint32_t index)
{
    const dk_generator_info *g = in->setting->generator;
    if (!g || index < TRACK_CELL_PARAM || index - TRACK_CELL_PARAM >= g->param_count)
        return 0;
    return &g->params[index - TRACK_CELL_PARAM];
}

static int32_t param_min(const dk_generator_param *p)
{
    return p->kind == DK_GENERATOR_CHOICE ? 0 : p->min;
}

/* The largest value of a parameter now: a length parameter ends at the track's length, when that is known. */
static int32_t param_max(const dk_generator_param *p, const track_input *in)
{
    if (p->kind == DK_GENERATOR_LENGTH_VALUE && in->length && (int32_t)in->length < p->max)
        return (int32_t)in->length;
    if (p->kind == DK_GENERATOR_CHOICE)
        return p->choice_count ? (int32_t)p->choice_count - 1 : 0;
    return p->max;
}

/* By the declared range, so the feel of a knob does not change with the track's length. */
static int is_large(const dk_generator_param *p)
{
    return p->kind != DK_GENERATOR_CHOICE && p->max - p->min > STEPPED_WIDTH_MAX;
}

static int32_t param_value(const dk_generator_param *p, const track_input *in, uint32_t index)
{
    return held(in->setting->values[index - TRACK_CELL_PARAM], param_min(p), param_max(p, in));
}

static uint32_t generator_index(const track_input *in)
{
    for (uint32_t i = 0; i < in->generator_count; ++i)
        if (&in->generators[i] == in->setting->generator)
            return i;
    return 0;
}

static int32_t last_generator(const track_input *in)
{
    return in->generator_count ? (int32_t)in->generator_count - 1 : 0;
}

uint32_t track_cells_count(const track_input *in)
{
    if (page_title_state(in) == PAGE_NO_TRACK)
        return 0;
    const dk_generator_info *g = in->setting->generator;
    return TRACK_CELL_PARAM + (g ? g->param_count : 0u);
}

static dk_cell number(int32_t min, int32_t max, int32_t value, uint32_t feel)
{
    return (dk_cell){.min = min, .max = max, .value = value, .feel = feel};
}

void track_cells_fill(const track_input *in, uint32_t index, dk_cell *out)
{
    const dk_generator_param *p = param_of(in, index);
    if (index == TRACK_CELL_ON)
        *out = number(0, 1, in->setting->on ? 1 : 0, DK_FEEL_STEPPED);
    else if (index == TRACK_CELL_GENERATOR && !in->setting->generator)
        *out = number(0, GONE_MAX, GONE_AT, DK_FEEL_STEPPED);
    else if (index == TRACK_CELL_GENERATOR)
        *out = number(0, last_generator(in), (int32_t)generator_index(in), DK_FEEL_STEPPED);
    else if (!p)
        *out = number(0, 0, 0, DK_FEEL_STEPPED);
    else if (is_large(p))
        *out = number(param_min(p) * WORD, param_max(p, in) * WORD,
                      param_value(p, in, index) * WORD, DK_ROW_ENCODER);
    else
        *out = number(param_min(p), param_max(p, in), param_value(p, in, index), DK_FEEL_STEPPED);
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
        const dk_generator_info *g = in->setting->generator;
        face_of(out, "Gen", g ? (int32_t)generator_index(in) : 0, 0, last_generator(in));
        dk_text_copy(out->text, TRACK_CELL_TEXT_MAX, g ? g->label : "?");
        return;
    }
    const dk_generator_param *p = param_of(in, index);
    if (!p)
        return;
    face_of(out, p->label, param_value(p, in, index), param_min(p), param_max(p, in));
    if (p->kind == DK_GENERATOR_CHOICE && p->choices && (uint32_t)out->value < p->choice_count)
        dk_text_copy(out->text, TRACK_CELL_TEXT_MAX, p->choices[out->value]);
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
    out->freeze = func && !on && page_title_state(in) == PAGE_EDIT;
    return 1;
}

static int edit_generator(page_edit *out, const track_input *in, int32_t value)
{
    const int gone = !in->setting->generator;
    if (!in->generator_count || value == (gone ? GONE_AT : (int32_t)generator_index(in)))
        return 0;
    out->generator = &in->generators[gone ? 0 : held(value, 0, last_generator(in))];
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
    const dk_generator_param *p = param_of(in, index);
    if (!p)
        return 0;
    const int32_t to = held(is_large(p) ? value / WORD : value, param_min(p), param_max(p, in));
    if (to == param_value(p, in, index))
        return 0;
    out->has_value = 1;
    out->param = index - TRACK_CELL_PARAM;
    out->value = to;
    return 1;
}
