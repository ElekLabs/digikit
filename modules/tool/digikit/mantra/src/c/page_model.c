/* page_model: see page_model.h. */
#include "page_model.h"

#define COARSE_STEP 8

static void copy(char *to, const char *from, uint32_t cap)
{
    uint32_t n = 0;
    while (from[n] && n + 1u < cap) {
        to[n] = from[n];
        ++n;
    }
    to[n] = 0;
}

static uint32_t append(char *to, uint32_t at, uint32_t cap, const char *from)
{
    while (*from && at + 1u < cap)
        to[at++] = *from++;
    to[at] = 0;
    return at;
}

static void number_text(char *out, uint32_t cap, int32_t value)
{
    char digits[12];
    uint32_t n = 0, at = 0;
    uint32_t v = value < 0 ? (uint32_t)(-(int64_t)value) : (uint32_t)value;
    do {
        digits[n++] = (char)('0' + v % 10u);
        v /= 10u;
    } while (v > 0);
    if (value < 0 && at + 1u < cap)
        out[at++] = '-';
    while (n > 0 && at + 1u < cap)
        out[at++] = digits[--n];
    out[at] = 0;
}

/* The largest value of a parameter now: a length parameter ends at the track's length, when that is known. */
static int32_t param_max(const dk_generator_param *p, const page_input *in)
{
    if (p->kind == DK_GENERATOR_LENGTH_VALUE && in->length && (int32_t)in->length < p->max)
        return (int32_t)in->length;
    if (p->kind == DK_GENERATOR_CHOICE)
        return p->choice_count ? (int32_t)p->choice_count - 1 : 0;
    return p->max;
}

static int32_t param_min(const dk_generator_param *p)
{
    return p->kind == DK_GENERATOR_CHOICE ? 0 : p->min;
}

static int32_t held(int32_t v, int32_t lo, int32_t hi)
{
    return v < lo ? lo : (v > hi ? hi : v);
}

static uint32_t generator_index(const page_input *in, const dk_generator_info *g)
{
    for (uint32_t i = 0; i < in->generator_count; ++i)
        if (&in->generators[i] == g)
            return i;
    return in->generator_count;
}

static void fill_generator(page_cell *c, const page_input *in)
{
    const dk_generator_info *g = in->setting->generator;
    c->used = 1;
    copy(c->label, "Gen", PAGE_TEXT_MAX);
    c->min = 0;
    c->max = in->generator_count ? (int32_t)in->generator_count - 1 : 0;
    if (!g) {
        c->value = 0;
        copy(c->text, "?", PAGE_TEXT_MAX);
        return;
    }
    c->value = (int32_t)generator_index(in, g);
    copy(c->text, g->label, PAGE_TEXT_MAX);
}

static void fill_on(page_cell *c, const page_input *in)
{
    c->used = 1;
    c->toggle = 1;
    copy(c->label, "On", PAGE_TEXT_MAX);
    c->min = 0;
    c->max = 1;
    c->value = in->setting->on ? 1 : 0;
    copy(c->text, c->value ? "ON" : "OFF", PAGE_TEXT_MAX);
}

static void fill_param(page_cell *c, const page_input *in, uint32_t index)
{
    const dk_generator_info *g = in->setting->generator;
    const dk_generator_param *p = &g->params[index];
    c->used = 1;
    copy(c->label, p->label, PAGE_TEXT_MAX);
    c->min = param_min(p);
    c->max = param_max(p, in);
    c->value = held(in->setting->values[index], c->min, c->max);
    if (p->kind == DK_GENERATOR_CHOICE && p->choices && (uint32_t)c->value < p->choice_count)
        copy(c->text, p->choices[c->value], PAGE_TEXT_MAX);
    else
        number_text(c->text, PAGE_TEXT_MAX, c->value);
}

static uint32_t pages_of(const dk_generator_info *g)
{
    return g && g->param_count > PAGE_PARAMS ? 2u : 1u;
}

/* The parameter that cell `cell` shows on `page`, or the count when it shows none: on the first page the cells C and D (2 and 3) show parameters 0 and 1, on the second A and B (0 and 1) show 2 and 3. */
static uint32_t param_of(const dk_generator_info *g, uint32_t page, uint32_t cell)
{
    const uint32_t first = page == 0u ? 2u : 0u;
    if (cell < first || cell >= first + PAGE_PARAMS)
        return GENERATOR_MAX_PARAMS;
    const uint32_t index = page * PAGE_PARAMS + cell - first;
    return g && index < g->param_count ? index : GENERATOR_MAX_PARAMS;
}

static uint32_t append_upper(char *to, uint32_t at, uint32_t cap, const char *from)
{
    for (; *from && at + 1u < cap; ++from)
        to[at++] = *from >= 'a' && *from <= 'z' ? (char)(*from - 'a' + 'A') : *from;
    to[at] = 0;
    return at;
}

/* "T3 GRAVITY": the track and the generator's label (the ON cell shows on and off), with TAKEN after it when another module owns the track; a generator this build lacks is "T3 NO GENERATOR". */
static void make_title(page_model *m, const page_input *in)
{
    char number[12];
    uint32_t at = 0;
    if (m->state == PAGE_NO_TRACK) {
        copy(m->title, "NO TRACK", PAGE_TITLE_MAX);
        return;
    }
    number_text(number, sizeof number, in->track + 1);
    at = append(m->title, at, PAGE_TITLE_MAX, "T");
    at = append(m->title, at, PAGE_TITLE_MAX, number);
    at = append(m->title, at, PAGE_TITLE_MAX, " ");
    if (m->state == PAGE_GONE) {
        append(m->title, at, PAGE_TITLE_MAX, "NO GENERATOR");
        return;
    }
    at = append_upper(m->title, at, PAGE_TITLE_MAX, in->setting->generator->label);
    if (m->state == PAGE_TAKEN) {
        at = append(m->title, at, PAGE_TITLE_MAX, " ");
        append(m->title, at, PAGE_TITLE_MAX, "TAKEN");
    }
}

/* The row of steps: the page of the trig keys, the steps the track has on it, and where the playhead is. A length or a page that is not known (busy, a pattern change, a port without the
 * page) has no row: a guessed page would show steps the trig keys do not. */
static void make_steps(page_model *m, const page_input *in)
{
    const uint32_t length = in->steps_page < 0 ? 0u : in->length;
    m->first_step = in->steps_page < 0 ? 0u : (uint32_t)in->steps_page * PAGE_STEPS;
    m->step_count = m->first_step >= length               ? 0u
                    : length - m->first_step < PAGE_STEPS ? length - m->first_step
                                                          : PAGE_STEPS;
    m->playhead = PAGE_NO_PLAYHEAD;
    if (in->position >= (int32_t)m->first_step &&
        (uint32_t)in->position < m->first_step + m->step_count)
        m->playhead = in->position - (int32_t)m->first_step;
}

static page_state state_of(const page_input *in)
{
    if (in->track < 0 || !in->setting)
        return PAGE_NO_TRACK;
    if (!in->setting->generator)
        return PAGE_GONE;
    return in->taken && in->setting->on ? PAGE_TAKEN : PAGE_EDIT;
}

void page_model_make(page_model *out, const page_input *in)
{
    *out = (page_model){.state = state_of(in)};
    make_title(out, in);
    if (out->state == PAGE_NO_TRACK)
        return;
    const dk_generator_info *g = in->setting->generator;
    make_steps(out, in);
    out->pages = pages_of(g);
    out->page = in->page < out->pages ? in->page : out->pages - 1u;
    if (out->page == 0u) {
        fill_on(&out->cells[0], in);
        fill_generator(&out->cells[1], in);
    }
    for (uint32_t cell = 0; cell < PAGE_CELLS; ++cell) {
        const uint32_t index = param_of(g, out->page, cell);
        if (index < GENERATOR_MAX_PARAMS)
            fill_param(&out->cells[cell], in, index);
    }
}

uint32_t page_model_step(const page_model *m, int32_t direction)
{
    if (direction < 0)
        return m->page > 0u ? m->page - 1u : 0u;
    return m->page + 1u < m->pages ? m->page + 1u : m->page;
}

/* `value` moved by `delta` steps of `step` and held to the range, without overflow. */
static int32_t moved(int32_t value, int32_t delta, int32_t step, int32_t lo, int32_t hi)
{
    const int64_t at = (int64_t)value + (int64_t)delta * step;
    return at < lo ? lo : (at > hi ? hi : (int32_t)at);
}

/* Turning B: the generator at the table's index moved by `delta`; a track with no known generator starts at the first. */
static int turn_generator(page_edit *out, const page_input *in, int32_t delta)
{
    const dk_generator_info *g = in->setting->generator;
    if (!in->generator_count)
        return 0;
    const int32_t at = g ? (int32_t)generator_index(in, g) : 0;
    const int32_t to = g ? moved(at, delta, 1, 0, (int32_t)in->generator_count - 1) : 0;
    if (g && to == at)
        return 0;
    out->generator = &in->generators[to];
    out->has_value = 0;
    return 1;
}

/* Turning A: right switches on, left switches off; the same direction again changes nothing. The generator and the values are as stored (no generator when it is gone). Left with FUNC held, on a track that is on
 * and that mantra drives (its generator is known, no other module owns it), is a Freeze: the edit says so and the caller turns the track off when the Freeze was made. */
static int turn_on(page_edit *out, const page_input *in, page_state state, int32_t delta,
                   uint32_t func)
{
    const uint32_t on = delta > 0 ? 1u : 0u;
    if (on == (in->setting->on ? 1u : 0u))
        return 0;
    out->on = on;
    out->freeze = func && !on && state == PAGE_EDIT;
    out->generator = in->setting->generator;
    out->has_value = 0;
    return 1;
}

static int turn_param(page_edit *out, const page_input *in, uint32_t index, int32_t delta,
                      uint32_t coarse)
{
    const dk_generator_info *g = in->setting->generator;
    const dk_generator_param *p = &g->params[index];
    const int32_t lo = param_min(p), hi = param_max(p, in);
    const int32_t step = coarse && p->kind != DK_GENERATOR_CHOICE ? COARSE_STEP : 1;
    const int32_t now = held(in->setting->values[index], lo, hi);
    const int32_t to = moved(now, delta, step, lo, hi);
    if (to == now)
        return 0;
    out->generator = g;
    out->has_value = 1;
    out->param = index;
    out->value = to;
    return 1;
}

int page_model_turn(page_edit *out, const page_input *in, uint32_t encoder, int32_t delta,
                    uint32_t coarse, uint32_t func)
{
    page_model m;
    if (delta == 0 || encoder >= PAGE_CELLS)
        return 0;
    page_model_make(&m, in);
    if (m.state == PAGE_NO_TRACK)
        return 0;
    *out = (page_edit){.on = in->setting->on ? 1u : 0u};
    if (m.page == 0u && encoder == 0u)
        return turn_on(out, in, m.state, delta, func);
    if (m.page == 0u && encoder == 1u)
        return turn_generator(out, in, delta);
    const uint32_t index = param_of(in->setting->generator, m.page, encoder);
    if (index >= GENERATOR_MAX_PARAMS)
        return 0;
    return turn_param(out, in, index, delta, coarse);
}
