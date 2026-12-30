/* mantra_steps: see mantra_steps.h. One group of four steps is under each knob.
 * A step that plays is filled, a trig that rests is an outline, and a step with no trig is a dot.
 * The current step has a bar below. */
#include "mantra_steps.h"

#include <dk/ui/ui.h>

enum {
    GROUP_X = 22,
    STEPS_Y = 46,
    STEP_W = 5,
    STEP_H = 8,
    STEP_GAP = 1,
    STEPS_PER_GROUP = 4,
    DOT_X = (STEP_W - 1) / 2, /* the dot of a step with no trig, inside the step's place */
    DOT_Y = STEPS_Y + STEP_H / 2 - 1,
    DOT_H = 2,
    GROUP_PITCH = DK_PARAM_CELL_PITCH,
    PLAYHEAD_Y = STEPS_Y + STEP_H + 1
};

mantra_steps mantra_steps_make(const track_input *in)
{
    mantra_steps s = {0, 0, PAGE_NO_PLAYHEAD};
    const uint32_t length = in->steps_page < 0 ? 0u : in->length;
    s.first = in->steps_page < 0 ? 0u : (uint32_t)in->steps_page * PAGE_STEPS;
    s.count = s.first >= length               ? 0u
              : length - s.first < PAGE_STEPS ? length - s.first
                                              : PAGE_STEPS;
    if (in->position >= (int32_t)s.first && (uint32_t)in->position < s.first + s.count)
        s.playhead = in->position - (int32_t)s.first;
    return s;
}

static int is_set(const uint8_t *mask, uint32_t step)
{
    return (mask[step >> 3] >> (step & 7u)) & 1u;
}

static void draw_step(const dk_canvas *canvas, uint32_t at, int trig, int picked, int playhead)
{
    const int32_t x = GROUP_X + (int32_t)(at / STEPS_PER_GROUP) * GROUP_PITCH +
                      (int32_t)(at % STEPS_PER_GROUP) * (STEP_W + STEP_GAP);
    if (!trig)
        canvas->fill_rect(canvas, x + DOT_X, DOT_Y, x + DOT_X, DOT_Y + DOT_H - 1, 1);
    else if (picked)
        canvas->fill_rect(canvas, x, STEPS_Y, x + STEP_W - 1, STEPS_Y + STEP_H - 1, 1);
    else
        canvas->frame_rect(canvas, x, STEPS_Y, x + STEP_W - 1, STEPS_Y + STEP_H - 1, 1);
    if (playhead)
        canvas->fill_rect(canvas, x, PLAYHEAD_Y, x + STEP_W - 1, PLAYHEAD_Y, 1);
}

void mantra_steps_draw(const dk_canvas *canvas, const mantra_steps *steps, const uint8_t *mask,
                       const uint8_t *trigs)
{
    for (uint32_t at = 0; at < steps->count; ++at) {
        const uint32_t step = steps->first + at;
        draw_step(canvas, at, is_set(trigs, step), is_set(mask, step),
                  (int32_t)at == steps->playhead);
    }
}
