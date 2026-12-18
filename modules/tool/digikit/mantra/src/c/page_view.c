/* page_view: see page_view.h. Layout of the 128 x 64 screen, in the pixels of the stock parameter page (finding 203 section 7):
 *   the title strip on top (8 rows);
 *   four knob cells where the stock page's first row has them: the highlight of cell c starts at x 21 + 26c, its top row is y 13 (the knob box is x 24 + 26c); the space left of them stays empty;
 *   the page dots at the right edge, where the stock page has them;
 *   one row of 16 steps below, in four groups of four, each group under its knob: group g starts at x 22 + 26g, a step is a box 5 wide and 8 high with a gap of 1, the row's top is y 46.
 * No component draws a row of steps (the track toggle grid has labelled cells in two fixed rows, the steps glyph is one picture of a knob's size), so the steps are drawn here: a played step is a filled box, a rested
 * one an outline, and the step playing now has a bar under its box, which keeps both kinds apart. */
#include "page_view.h"

#include <dk/ui.h>

enum {
    KNOBS_X = 21,
    KNOBS_Y = 13,
    KNOBS_W = (PAGE_CELLS - 1) * DK_PARAM_CELL_PITCH + DK_PARAM_CELL_W,
    DOTS_X = 125,
    GROUP_X = 22,
    STEPS_Y = 46,
    STEP_W = 5,
    STEP_H = 8,
    STEP_GAP = 1,
    STEPS_PER_GROUP = 4,
    GROUP_PITCH = DK_PARAM_CELL_PITCH,
    PLAYHEAD_Y = STEPS_Y + STEP_H + 1,
    STATE_UNIT = 256
};

/* The value in capitals, as the stock cells show theirs: a lower-case value has descenders that run below the 25 rows of the highlight. `dk_param_text` then cuts it to the whole characters that fit the cell. */
static const char *capitals(char out[DK_PARAM_TEXT_MAX + 1], const char *from)
{
    uint32_t n = 0;
    for (; from[n] && n < DK_PARAM_TEXT_MAX; ++n)
        out[n] = from[n] >= 'a' && from[n] <= 'z' ? (char)(from[n] - 'a' + 'A') : from[n];
    out[n] = 0;
    return out;
}

static void cell_of(dk_param_cell *to, const page_cell *from, uint32_t selected,
                    const dk_glyph *toggle, char text[DK_PARAM_TEXT_MAX + 1])
{
    *to = (dk_param_cell){.state = from->used ? DK_CELL_NORMAL : DK_CELL_EMPTY};
    if (!from->used)
        return;
    to->label = from->label;
    to->value_text = capitals(text, from->text);
    to->value = from->value;
    to->min = from->min;
    to->max = from->max;
    to->selected = selected;
    if (!from->toggle)
        return;
    /* a states glyph (the switch) takes its state in knob units, 256 to the state */
    to->glyph = toggle;
    to->value = from->value * STATE_UNIT;
    to->max = from->max * STATE_UNIT;
}

static void draw_knobs(const dk_canvas *canvas, const page_model *model, uint32_t selected,
                       const dk_glyph *knob, const dk_glyph *toggle)
{
    const dk_sub_canvas box = dk_canvas_sub(canvas, KNOBS_X, KNOBS_Y, KNOBS_W, DK_PARAM_CELL_H);
    dk_param_cell cells[PAGE_CELLS];
    char text[PAGE_CELLS][DK_PARAM_TEXT_MAX + 1];
    for (uint32_t k = 0; k < PAGE_CELLS; ++k)
        cell_of(&cells[k], &model->cells[k], k == selected, toggle, text[k]);
    dk_param_row_draw(&box.canvas, cells, PAGE_CELLS, knob, NULL);
}

static void draw_dots(const dk_canvas *canvas, const page_model *model)
{
    const dk_sub_canvas box =
        dk_canvas_sub(canvas, DOTS_X, 0, DK_PAGE_DOTS_WIDTH, (int32_t)canvas->height);
    dk_page_dots_draw(&box.canvas, model->page, model->pages, NULL);
}

static int plays(const uint8_t *mask, uint32_t step)
{
    return (mask[step >> 3] >> (step & 7u)) & 1u;
}

static void draw_step(const dk_canvas *canvas, uint32_t at, int played, int playhead)
{
    const int32_t x = GROUP_X + (int32_t)(at / STEPS_PER_GROUP) * GROUP_PITCH +
                      (int32_t)(at % STEPS_PER_GROUP) * (STEP_W + STEP_GAP);
    if (played)
        canvas->fill_rect(canvas, x, STEPS_Y, x + STEP_W - 1, STEPS_Y + STEP_H - 1, 1);
    else
        canvas->frame_rect(canvas, x, STEPS_Y, x + STEP_W - 1, STEPS_Y + STEP_H - 1, 1);
    if (playhead)
        canvas->fill_rect(canvas, x, PLAYHEAD_Y, x + STEP_W - 1, PLAYHEAD_Y, 1);
}

static void draw_steps(const dk_canvas *canvas, const page_model *model, const uint8_t *mask)
{
    for (uint32_t at = 0; at < model->step_count; ++at)
        draw_step(canvas, at, plays(mask, model->first_step + at), (int32_t)at == model->playhead);
}

void page_view_draw(const dk_canvas *canvas, const page_model *model, const uint8_t *mask,
                    uint32_t selected, const dk_glyph *knob, const dk_glyph *toggle)
{
    const dk_sub_canvas strip =
        dk_canvas_sub(canvas, 0, 0, (int32_t)canvas->width, DK_STRIP_TITLE_H);
    canvas->fill_rect(canvas, 0, 0, (int32_t)canvas->width - 1, (int32_t)canvas->height - 1, 0);
    dk_title_bar_draw(&strip.canvas, model->title, NULL);
    draw_knobs(canvas, model, selected, knob, toggle);
    draw_dots(canvas, model);
    if (model->state != PAGE_NO_TRACK)
        draw_steps(canvas, model, mask);
}
